% A tour of the plotting functions.
x = linspace(0, 2*pi, 200);

figure('Name', 'Lines')
plot(x, sin(x), 'LineWidth', 2)
hold on
plot(x, cos(x), '--', 'LineWidth', 2)
plot(x(1:20:end), sin(x(1:20:end)), 'ko', 'MarkerFaceColor', 'y')
hold off
grid on
title('Sine and cosine')
xlabel('x (rad)')
ylabel('y')
legend('sin(x)', 'cos(x)', 'samples', 'Location', 'southwest')

figure('Name', 'Surface')
[X, Y] = meshgrid(-2:0.1:2);
Z = X .* exp(-X.^2 - Y.^2);
surf(X, Y, Z)
colorbar
xlabel('x'), ylabel('y'), zlabel('z')
title('z = x exp(-x^2 - y^2)')

figure('Name', 'Panels')
subplot(2, 2, 1)
bar([3 5 2; 4 1 6; 2 2 3])
title('bar')
subplot(2, 2, 2)
histogram(randn(1, 1000), 20)
title('histogram')
subplot(2, 2, 3)
contourf(X, Y, Z)
title('contourf')
subplot(2, 2, 4)
stem(0:10, exp(-(0:10)/4), 'filled')
title('stem')
sgtitle('Four kinds of plot')
