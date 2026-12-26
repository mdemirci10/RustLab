% C and Rust code from a block diagram and from a function. The programs need a C compiler
% or Rust; without one the code is written but not built.
folder = tempname;
mkdir(folder)
old = cd(folder);

%% A digital controller for a motor
m = 'motor_control';
if bdIsLoaded(m), close_system(m, 0); end
new_system(m);
set_param(m, 'Solver', 'ode4', 'FixedStep', '0.01', 'StopTime', '5', 'SaveFormat', 'Array');
add_block('simulink/Sources/Step', [m '/Wanted'], 'Time', '0.5', 'After', '100');
add_block('simulink/Math Operations/Sum', [m '/Error'], 'Inputs', '|+-');
add_block('simulink/Discrete/Discrete PID Controller', [m '/Controller'], 'P', '0.4', 'I', '0.8', 'D', '0', 'SampleTime', '0.05');
add_block('simulink/Discontinuities/Saturation', [m '/Supply'], 'UpperLimit', '24', 'LowerLimit', '-24');
add_block('simulink/Continuous/Transfer Fcn', [m '/Motor'], 'Numerator', '8', 'Denominator', '[0.02 0.5 1]');
add_block('simulink/Sinks/Out1', [m '/Speed']);
add_line(m, {'Wanted/1', 'Error/1', 'Controller/1', 'Supply/1', 'Motor/1', 'Motor/1'}, ...
            {'Error/1', 'Controller/1', 'Supply/1', 'Motor/1', 'Error/2', 'Speed/1'});
arrangeSystem(m);

%% Write the C program, run it, and compare it with the simulation
result = rtwbuild(m);
out = sim(m);
if ~isempty(result.Program)
    [~, text] = system(['"' result.Program '"']);
    rows = splitlines(strtrim(text));
    speed = cellfun(@(r) str2double(extractAfter(r, ',')), rows(2:end));
    fprintf('Greatest difference between the program and the simulation: %g\n', max(abs(speed - out.yout)));
    plot(out.tout, out.yout, out.tout, speed, '--');
    legend('simulation', 'C program'); xlabel('Time (s)'); ylabel('Speed'); grid on
end

%% The same controller in Rust
set_param(m, 'TargetLang', 'Rust');
result = rtwbuild(m);
if ~isempty(result.Program)
    [~, text] = system(['"' result.Program '"']);
    rows = splitlines(strtrim(text));
    speed = cellfun(@(r) str2double(extractAfter(r, ',')), rows(2:end));
    fprintf('Greatest difference between the Rust program and the simulation: %g\n', max(abs(speed - out.yout)));
end

%% Simulate with compiled code
set_param(m, 'StopTime', '500');
sim(m, 'SimulationMode', 'accelerator'); % the first run compiles
tic, a = sim(m); normal = toc;
tic, b = sim(m, 'SimulationMode', 'accelerator'); fast = toc;
fprintf('Simulation in %.0f ms, with the accelerator in %.0f ms, difference %g\n', 1000*normal, 1000*fast, max(abs(a.yout - b.yout)));

%% A function of its own
writelines(["function y = smooth3(x)", "% Mean of each value and its neighbours", "n = numel(x); y = x;", ...
    "for k = 2:n-1", "    y(k) = (x(k-1) + x(k) + x(k+1))/3;", "end", "end"], 'smooth3.m');
codegen smooth3 -args {zeros(1, 8)}
type(fullfile('codegen', 'lib', 'smooth3', 'smooth3.c'))
codegen smooth3 -args {zeros(1, 8)} -lang:rust
type(fullfile('codegen', 'rust', 'smooth3', 'src', 'lib.rs'))

cd(old)
rmdir(folder, 's')
