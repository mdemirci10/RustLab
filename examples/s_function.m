% Use a block written in C in a diagram.
% This needs a C compiler: Xcode's command line tools, gcc, clang or Visual C++.
source = fullfile(fileparts(which('s_function')), 'smoother.c');
folder = tempname;
mkdir(folder)
mex(source, '-outdir', folder)
addpath(folder)

m = 'smoothing';
if bdIsLoaded(m), close_system(m, 0); end
new_system(m);
set_param(m, 'StopTime', '10', 'SaveFormat', 'Array');
add_block('simulink/Sources/Pulse Generator', [m '/Pulse'], 'Period', '5', 'PulseWidth', '50');
add_block('simulink/User-Defined Functions/S-Function', [m '/Smoother'], 'FunctionName', 'smoother', 'Parameters', '0.2, 0.1');
add_block('simulink/Discrete/Discrete Transfer Fcn', [m '/Same'], 'Numerator', '0.2', 'Denominator', '[1 -0.8]', 'SampleTime', '0.1');
add_block('simulink/Sinks/Out1', [m '/Out1']);
add_block('simulink/Sinks/Out1', [m '/Out2']);
add_line(m, {'Pulse/1', 'Smoother/1', 'Pulse/1', 'Same/1'}, {'Smoother/1', 'Out1/1', 'Same/1', 'Out2/1'});
out = sim(m);
fprintf('Largest difference from the same filter made of a library block: %.1e\n', max(abs(diff(out.yout, 1, 2))))

plot(out.tout, out.yout(:, 1), 'LineWidth', 2)
xlabel('Time (s)')
title('A block written in C')

close_system(m, 0)
clear mex
rmpath(folder)
rmdir(folder, 's')
