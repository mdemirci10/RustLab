% Two rods that swing from each other, built from rigid bodies and joints, and their motion as a film.
name = 'two_rods';
new_system(name);
add = @(kind, block, varargin) add_block(kind, [name '/' block], varargin{:});
half = {'TranslationMethod', 'Cartesian', 'TranslationCartesianOffset', '[0.25 0 0]'};
rod = {'BrickDimensions', '[0.5 0.03 0.03]', 'Density', '2700'};

add('World Frame', 'World', 'Position', [40 50 80 90]);
add('Solver Configuration', 'Solver', 'Position', [30 120 90 160]);
add('Mechanism Configuration', 'Gravity', 'GravityVector', '[0 -9.80665 0]', 'Position', [40 190 80 230]);
add('Revolute Joint', 'Joint 1', 'PositionTargetValue', '30', 'Position', [140 40 190 100]);
add('Rigid Transform', 'To center 1', half{:}, 'Position', [250 50 290 90]);
add('Brick Solid', 'Rod 1', rod{:}, 'Position', [340 120 380 160]);
add('Rigid Transform', 'To end 1', half{:}, 'Position', [340 50 380 90]);
add('Revolute Joint', 'Joint 2', 'PositionTargetValue', '60', 'Position', [440 40 490 100]);
add('Rigid Transform', 'To center 2', half{:}, 'Position', [550 50 590 90]);
add('Brick Solid', 'Rod 2', rod{:}, 'Position', [640 50 680 90]);

add_line(name, {'World/RConn1', 'Solver/RConn1', 'Gravity/RConn1', 'Joint 1/RConn1', 'To center 1/RConn1', 'To center 1/RConn1', 'To end 1/RConn1', 'Joint 2/RConn1', 'To center 2/RConn1'}, ...
    {'Joint 1/LConn1', 'World/RConn1', 'World/RConn1', 'To center 1/LConn1', 'To end 1/LConn1', 'Rod 1/LConn1', 'Joint 2/LConn1', 'To center 2/LConn1', 'Rod 2/LConn1'});
set_param(name, 'SimscapeLogType', 'all', 'StopTime', '5', 'RelTol', '1e-6', 'MaxStep', '0.02');
out = sim(name);

% Where the ends of the rods are, from the angles of the joints
t = 0:0.05:5;
angle = @(joint) interp1(out.tout, joint.q.series.values, t);
a = angle(out.simlog.Joint_1);
b = a + angle(out.simlog.Joint_2);
x = 0.5 * [0 * t; cos(a); cos(a) + cos(b)];
y = 0.5 * [0 * t; sin(a); sin(a) + sin(b)];

figure
trace = plot(x(3, 1), y(3, 1), 'Color', [0.7 0.7 0.7]);
hold on
rods = plot(x(:, 1), y(:, 1), 'o-', 'LineWidth', 3);
axis equal
axis([-1.1 1.1 -1.1 1.1])
title('Two rods')
for k = 1:numel(t)
    set(rods, 'XData', x(:, k), 'YData', y(:, k));
    set(trace, 'XData', x(3, 1:k), 'YData', y(3, 1:k));
    drawnow
end
close_system(name, 0);
