% Block diagrams from a program: build, run, change and compare.

%% A thermostat: a heater switched by a relay, and a room that loses heat
m = 'thermostat';
if bdIsLoaded(m), close_system(m, 0); end
new_system(m);
add_block('simulink/Sources/Constant', [m '/Target'], 'Value', '21');
add_block('simulink/Math Operations/Sum', [m '/Error'], 'Inputs', '|+-');
add_block('simulink/Discontinuities/Relay', [m '/Relay'], 'OnSwitchValue', '0.5', 'OffSwitchValue', '-0.5', 'OnOutputValue', 'power');
add_block('simulink/Math Operations/Sum', [m '/Balance'], 'Inputs', '|+-');
add_block('simulink/Continuous/Integrator', [m '/Room'], 'InitialCondition', '15');
add_block('simulink/User-Defined Functions/Fcn', [m '/Loss'], 'Expr', '0.1*(u - 5)');
add_block('simulink/Sinks/Out1', [m '/Temperature']);
add_line(m, {'Target/1', 'Error/1', 'Relay/1', 'Balance/1', 'Room/1', 'Room/1', 'Loss/1', 'Room/1'}, ...
            {'Error/1', 'Relay/1', 'Balance/1', 'Room/1', 'Error/2', 'Loss/1', 'Balance/2', 'Temperature/1'});
arrangeSystem(m);

%% The same model with two heaters
figure('Name', 'Thermostat');
hold on
for power = [2 4]
    out = sim(m, 'StopTime', '30');
    room = out.yout{1}.Values;
    plot(room.Time, room.Data);
end
hold off
grid on
legend('2 degrees per minute', '4 degrees per minute');
xlabel('Time (minutes)');
ylabel('Temperature');

%% Linear model of a loop, with its poles
new_system('spring');
add_block('built-in/Inport', 'spring/Force');
add_block('built-in/StateSpace', 'spring/Mass', 'A', '[0 1; -4 -0.4]', 'B', '[0; 1]', 'C', '[1 0]', 'D', '0');
add_block('built-in/Outport', 'spring/Position');
add_line('spring', {'Force/1', 'Mass/1'}, {'Mass/1', 'Position/1'});
[A, B, C, D] = linmod('spring');
poles = eig(A)
close_system('spring', 0);
open_system(m);
