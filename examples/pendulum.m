% A damped pendulum solved with ode45.
g = 9.81; L = 1; c = 0.3;
f = @(t, y) [y(2); -g / L * sin(y(1)) - c * y(2)];
[t, y] = ode45(f, [0 15], [pi / 2; 0]);

subplot(2, 1, 1)
plot(t, y(:, 1), 'LineWidth', 1.5)
grid on
xlabel('time (s)'), ylabel('angle (rad)')
title('Damped pendulum')

subplot(2, 1, 2)
plot(y(:, 1), y(:, 2), 'r')
grid on
xlabel('angle (rad)'), ylabel('angular velocity (rad/s)')
title('Phase plane')

[~, k] = findpeaks(y(:, 1));
fprintf('Period: about %.2f s\n', mean(diff(t(k))));
