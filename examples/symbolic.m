% Calculate with formulas instead of numbers.
syms x a s t
f = x^3 - 6*x^2 + 11*x - 6
factor(f)
roots_of_f = solve(f == 0, x)

% Calculus
g = sin(x)*exp(-x);
dg = diff(g, x)
area = int(g, x, 0, inf)
taylor(g, x, 'Order', 6)
limit((1 + a/x)^x, x, inf)

% A differential equation, exact and as a plot
syms y(t)
Dy = diff(y, t);
sol = dsolve(diff(y, t, 2) + 2*Dy + 10*y == 0, y(0) == 1, Dy(0) == 0)
laplace(sol, t, s)

fplot(sol, [0 5])
title('Damped oscillation')

% Turn a formula into a function for numbers
h = matlabFunction(f);
h(0:5)
