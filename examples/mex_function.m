% Compile a function written in C and call it like any other.
% This needs a C compiler: Xcode's command line tools, gcc, clang or Visual C++.
source = fullfile(fileparts(which('mex_function')), 'moving_average.c');
folder = tempname;
mkdir(folder)
mex(source, '-outdir', folder)
addpath(folder)

t = linspace(0, 4*pi, 400);
x = sin(t) + 0.4*randn(size(t));
y = moving_average(x, 25);

% The same with the language itself, to compare.
z = filter(ones(1, 25)/25, 1, x);
fprintf('Largest difference after the start: %.1e\n', max(abs(y(25:end) - z(25:end))))

plot(t, x, '.', t, y, 'LineWidth', 2)
legend('noisy', 'moving average')
title('A function written in C')

clear mex
rmpath(folder)
rmdir(folder, 's')
