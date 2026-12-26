% The slow swing of an aircraft between height and speed (the phugoid), with blocks of the
% aerospace library.
m = 1000;  Iyy = 1800;  S = 16;  c = 1.5;  g = 9.81;  h0 = 1000;

%% Steady flight: no pitching moment, lift equal to weight, thrust equal to drag
alpha = 0.05/0.9;
CL = 0.3 + 5*alpha;
[~, ~, ~, rho] = atmosisa(h0);
V = sqrt(2*m*g/(rho*S*CL));
thrust = dpressure([V 0 0], rho)*S*(0.03 + 0.05*CL^2);
fprintf('Steady at %.1f m/s (%.0f knots) with an incidence of %.1f degrees\n', V, convvel(V, 'm/s', 'kts'), rad2deg(alpha))

%% The model
if bdIsLoaded('aircraft'), close_system('aircraft', 0), end
new_system('aircraft')
add = @(lib, name, pos, varargin) add_block(lib, ['aircraft/' name], 'Position', pos, varargin{:});
add('aero/3DOF (Body Axes)', 'Aircraft', [330 60 450 220], 'Vm_0', 'V+5', 'theta_0', 'alpha', 'alpha_0', 'alpha', ...
    'pos_0', '[0 -h0]', 'mass', 'm', 'Iyy', 'Iyy', 'g', 'g');
add('aero/Incidence & Airspeed', 'Incidence', [510 150 580 200]);
add('built-in/Gain', 'Height', [510 85 560 115], 'Gain', '[0 -1]', 'Multiplication', 'Matrix(K*u)');
add('aero/ISA Atmosphere Model', 'Air', [630 60 720 140]);
add('built-in/MATLABFunction', 'Forces', [130 60 260 220], 'Script', strjoin({
    'function [Fx, Fz, M] = forces(alpha, V, rho, q)'
    'c = 1.5;  Q = rho*V^2/2*16;'
    'CL = 0.3 + 5*alpha;  CD = 0.03 + 0.05*CL^2;'
    'Fx = Q*(CL*sin(alpha) - CD*cos(alpha));'
    'Fz = -Q*(CL*cos(alpha) + CD*sin(alpha));'
    'M = Q*c*(0.05 - 0.9*alpha - 12*q*c/(2*V));'}, newline));
add('built-in/Constant', 'Thrust', [130 15 180 45], 'Value', 'thrust*cos(alpha)');
add('built-in/Sum', 'Sum', [285 65 305 85]);
add('aero/Altimeter Indicator', 'Altimeter', [630 170 700 240]);
add('aero/Airspeed Indicator', 'Airspeed', [630 260 700 330], 'Limit', '160');
add('built-in/Outport', 'h', [780 95 810 109]);
add('built-in/Outport', 'V', [780 195 810 209]);
add_line('aircraft', {'Thrust/1', 'Forces/1', 'Sum/1', 'Forces/2', 'Forces/3', 'Aircraft/4', 'Aircraft/5', 'Height/1', ...
    'Incidence/1', 'Incidence/2', 'Air/4', 'Aircraft/2', 'Height/1', 'Incidence/2', 'Height/1', 'Incidence/2'}, ...
    {'Sum/1', 'Sum/2', 'Aircraft/1', 'Aircraft/2', 'Aircraft/3', 'Height/1', 'Incidence/1', 'Air/1', ...
    'Forces/1', 'Forces/2', 'Forces/3', 'Forces/4', 'Altimeter/1', 'Airspeed/1', 'h/1', 'V/1'}, 'autorouting', 'on');

%% Five meters per second too fast
out = sim('aircraft', 'StopTime', '120');
t = out.tout;  h = out.yout{1}.Values.Data;  speed = out.yout{2}.Values.Data;
[~, top] = findpeaks(h);
% Lanchester's formula leaves out that the tail resists pitching, which slows the swing.
damping = (dpressure([V 0 0], rho)*S*5/(m*V)) * (12*c/(2*V)) / 0.9;
simple = sqrt(2)*pi*V/g;
fprintf('Swings every %.1f s; Lanchester gives %.1f s, and %.1f s with pitch damping\n', ...
    mean(diff(t(top))), simple, simple*sqrt(1 + damping))
figure('Name', 'Phugoid')
subplot(2, 1, 1), plot(t, h), ylabel('Height (m)'), grid on
subplot(2, 1, 2), plot(t, speed), ylabel('Airspeed (m/s)'), xlabel('Time (s)'), grid on
