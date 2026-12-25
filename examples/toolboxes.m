% A look at control, signal processing, statistics, optimization and images.

%% Control: a motor with a controller
motor = tf(1, [0.5 1.5 1 0]);
C = pidtune(motor, 'PID');
loop = feedback(C*motor, 1);
info = stepinfo(loop);
fprintf('Rise time %.2f s, overshoot %.1f %%\n', info.RiseTime, info.Overshoot)
figure('Name', 'Step response'), step(loop)
figure('Name', 'Margins'), margin(C*motor)

%% Signals: find two tones in noise, and keep one
fs = 1000;
t = (0:1/fs:2)';
x = sin(2*pi*50*t) + 0.5*sin(2*pi*120*t) + randn(size(t));
[p, f] = pwelch(x, 512, [], [], fs);
[~, at] = findpeaks(p, 'SortStr', 'descend', 'NPeaks', 2);
fprintf('Tones near %s Hz\n', mat2str(round(sort(f(at)))'))
[b, a] = butter(4, [40 60]/(fs/2));
y = filtfilt(b, a, x);
figure('Name', 'Signals')
subplot(2, 1, 1), plot(f, 10*log10(p)), xlabel('Frequency (Hz)'), ylabel('dB/Hz')
subplot(2, 1, 2), plot(t(1:200), [x(1:200) y(1:200)]), legend('measured', 'filtered')

%% Statistics and curve fitting
u = (0:0.25:10)';
v = 3*exp(-0.4*u) + 0.05*randn(size(u));
curve = fit(u, v, 'exp1')

%% Optimization: the best mix under limits
% Maximise 5a + 4b with 6a + 4b <= 24 and a + 2b <= 6.
best = linprog([-5 -4], [6 4; 1 2], [24; 6], [], [], [0 0])

%% Images: count and measure objects
[X, Y] = meshgrid(1:120);
I = (X - 35).^2 + (Y - 40).^2 < 400 | (X - 85).^2 + (Y - 80).^2 < 625;
R = regionprops('table', bwareaopen(I, 20), 'Area', 'Centroid', 'EquivDiameter')
figure('Name', 'Images'), imshow(I), hold on
plot(R.Centroid(:, 1), R.Centroid(:, 2), 'r+', 'MarkerSize', 12)
