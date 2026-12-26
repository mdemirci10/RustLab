% Blocks of the add-on libraries, against functions and closed forms.
near = @(a, b, tol) assert(isequal(size(a), size(b)) && max(abs(double(a(:)) - double(b(:)))) <= tol, 'off by %g', max(abs(double(a(:)) - double(b(:)))));

%% Blocks without memory
x = [3; -1; 4; 1; -5; 9; 2; 6];
c = {
    'FFT', {}, x, fft(x)
    'FFT', {'InheritFFTLength', 'off', 'FFTLength', '16'}, x, fft(x, 16)
    'IFFT', {}, fft(x), complex(x)
    'Magnitude FFT', {}, x, abs(fft(x)) .^ 2
    'Magnitude FFT', {'mag_or_magsq', 'Magnitude'}, x, abs(fft(x))
    'DCT', {}, x, dct(x)
    'IDCT', {}, dct(x), x
    'Window Function', {'wintype', 'Hann'}, x, x .* hann(8)
    'Window Function', {}, x, x .* hamming(8)
    'Mean', {}, x, mean(x)
    'Mean', {}, reshape(x, 4, 2), mean(reshape(x, 4, 2))'
    'Variance', {}, x, var(x)
    'Standard Deviation', {}, x, std(x)
    'RMS', {}, x, rms(x)
    'Maximum', {}, x, 9
    'Minimum', {}, x, -5
    'Median', {}, x, median(x)
    'Sort', {'ordmode', 'Descending'}, x, sort(x, 'descend')
    'Histogram', {'umin', '-5', 'umax', '10', 'nbins', '3'}, x, [2; 4; 2]
    'Autocorrelation', {}, x, [173; 0; 0; 0; 0; 0; 0; 0]
    'dB Conversion', {}, 100, 20
    'dB Conversion', {'fcn', 'dBm', 'dB', 'Amplitude', 'R', '50'}, 10, 10 * log10(2) + 30
    'dB Gain', {'gain', '20'}, 3, 30
    'dB Gain', {'gain', '20', 'sigtype', 'Power (10*log10)'}, 3, 300
    'Normalization', {'bias', '0'}, x, x / norm(x)
    'Unwrap', {}, [0; 3; -3], unwrap([0; 3; -3])
    'Cumulative Sum', {}, x, cumsum(x)
    'Cumulative Product', {}, x, cumprod(x)
    'Flip', {}, x, flip(x)
    'Pad', {'numOutRows', '3'}, [1; 2], [1; 2; 0]
    'Pad', {'numOutRows', '1'}, [1; 2], 1
    'Create Diagonal Matrix', {}, [1; 2], diag([1 2])
    'Extract Diagonal', {}, [1 2; 3 4], [1; 4]
    'Determinant', {}, [1 2; 3 4], -2
    'Pseudoinverse', {}, [1 2; 3 4; 5 6], pinv([1 2; 3 4; 5 6])
    'Integer to Bit Converter', {}, [5; 1], [1; 0; 1; 0; 0; 1]
    'Bit to Integer Converter', {}, [1; 0; 1; 0; 0; 1], [5; 1]
    'M-PSK Modulator Baseband', {}, 5, exp(1i * (2 * pi * 6 / 8 + pi / 8))
    'Rectangular QAM Modulator Baseband', {}, 7, -1 - 1i
    };
r = x; for k = 0:7, r(k + 1) = x(1:8 - k)' * x(1 + k:8); end
c{strcmp(c(:, 1), 'Autocorrelation'), 4} = r;
for k = 1:size(c, 1)
    new_system('ad'); val = c{k, 3};
    add_block('built-in/Constant', 'ad/a', 'Value', 'val'); add_block(['dsp/' c{k, 1}], 'ad/b', c{k, 2}{:}); add_block('built-in/Outport', 'ad/y');
    add_line('ad', 'a/1', 'b/1'); add_line('ad', 'b/1', 'y/1');
    o = sim('ad', 'StopTime', '0'); d = o.yout{1}.Values.Data; e = c{k, 4};
    assert(numel(d) == numel(e) && max(abs(d(:) - e(:))) < 1e-9, '%s', c{k, 1});
    close_system('ad', 0);
end
new_system('ad'); add_block('built-in/Constant', 'ad/a', 'Value', '[1 2 3]'); add_block('built-in/Constant', 'ad/b', 'Value', '[4 5 7]');
add_block('dsp/Convolution', 'ad/c'); add_block('dsp/Cross Product', 'ad/x'); add_block('dsp/Sort', 'ad/s', 'sortmode', 'Value and index', 'ordmode', 'Descending');
for k = 1:4, add_block('built-in/Outport', sprintf('ad/o%d', k)); end
add_line('ad', {'a/1', 'b/1', 'a/1', 'b/1', 'b/1', 'c/1', 'x/1', 's/1', 's/2'}, {'c/1', 'c/2', 'x/1', 'x/2', 's/1', 'o1/1', 'o2/1', 'o3/1', 'o4/1'});
o = sim('ad', 'StopTime', '0'); g = @(k) reshape(o.yout{k}.Values.Data, 1, []);
near(g(1), conv([1 2 3], [4 5 7]), 1e-12); near(g(2), cross([1 2 3], [4 5 7]), 1e-12); assert(isequal(g(3), [7 5 4]) && isequal(g(4), [3 2 1]));
close_system('ad', 0);

%% Rates: a counter from 0 in steps of one second
n = 13;
c = {
    'Downsample', {'N', '3'}, 'floor(t/3)*3'
    'Downsample', {'N', '3', 'phase', '1', 'ic', '-7'}, '(t>=3).*(floor(t/3)*3-2)-7*(t<3)'
    'Upsample', {'N', '2'}, 't.*(mod(t,1)==0)'
    'Upsample', {'N', '2', 'phase', '1'}, 'floor(t).*(mod(t,1)~=0)'
    };
for k = 1:size(c, 1)
    chain({'dsp/' + string(c{k, 1}), c{k, 2}}, n);
    o = sim('rt'); t = o.yout{1}.Values.Time; near(o.yout{1}.Values.Data, eval(c{k, 3}), 1e-12);
    close_system('rt', 0);
end
% Frames overlap by one; unbuffering gives the samples back later. A delay behind shows the rate.
chain({'dsp/Buffer', {'N', '4', 'V', '1', 'ic', '-1'}}, 12); o = sim('rt'); y = o.yout{1}.Values.Data; t = o.yout{1}.Values.Time;
assert(size(y, 2) == 4 && isequal(y(t == 3, :), [-1 0 1 2]) && isequal(y(t == 6, :), [2 3 4 5]) && isequal(y(t == 8, :), [2 3 4 5]) && isequal(y(t == 0, :), [-1 -1 -1 -1]));
close_system('rt', 0);
chain({'dsp/Buffer', {'N', '4'}, 'dsp/Unbuffer', {'N', '4'}}, 12); o = sim('rt'); t = o.yout{1}.Values.Time; near(o.yout{1}.Values.Data, max(t - 4, 0), 1e-12); close_system('rt', 0);
chain({'dsp/Downsample', {'N', '3'}, 'built-in/UnitDelay', {'SampleTime', '-1'}}, 12); o = sim('rt'); t = o.yout{1}.Values.Time; near(o.yout{1}.Values.Data, max(floor(t / 3) * 3 - 3, 0), 1e-12); close_system('rt', 0);
% Polyphase filters
h = [1 2 3 4 5]; u = 0:12;
chain({'dsp/FIR Decimation', {'h', '[1 2 3 4 5]', 'D', '3'}}, 12); o = sim('rt'); y = filter(h, 1, u); t = o.yout{1}.Values.Time; near(o.yout{1}.Values.Data, y(floor(t / 3) * 3 + 1)', 1e-12); close_system('rt', 0);
chain({'dsp/FIR Interpolation', {'h', '[1 2 3 4 5]', 'L', '2'}}, 12); o = sim('rt'); v = zeros(1, 25); v(1:2:end) = u; near(o.yout{1}.Values.Data, filter(h, 1, v)', 1e-12); close_system('rt', 0);
% Without a sample time there is no rate to change
new_system('rt'); add_block('built-in/Constant', 'rt/a'); add_block('dsp/Buffer', 'rt/b'); add_block('built-in/Outport', 'rt/y'); add_line('rt', 'a/1', 'b/1'); add_line('rt', 'b/1', 'y/1');
try, sim('rt'); error('no'); catch e, assert(strcmp(e.identifier, 'Simulink:SampleTime:Inherited')); end
close_system('rt', 0);

%% Filters and statistics over time
rng(1); T = (0:40)'; w = randn(41, 1); sg = [T w]; assignin('base', 'sg', sg);
[b, a] = butter(4, 0.3); [z0, p0, k0] = butter(4, 0.3); [s, g] = zp2sos(z0, p0, k0); assignin('base', 's', s); assignin('base', 'g', g);
mv = @(f, n) arrayfun(@(k) f(w(max(k - n + 1, 1):k)), 1:41)'; z = [zeros(4, 1); w]; mz = @(f, n) arrayfun(@(k) f(z(k + 4 - n + 1:k + 4)), 1:41)';
cum = @(f) arrayfun(@(k) f(w(1:k)), 1:41)';
c = {
    'Biquad Filter', {'SOSMatrix', 's', 'ScaleValues', 'g'}, filter(b, a, w)
    'Moving Average', {}, filter(ones(1, 4) / 4, 1, w)
    'Moving Maximum', {'WindowLength', '5'}, mv(@max, 5)
    'Moving Minimum', {'WindowLength', '5'}, mv(@min, 5)
    'Moving RMS', {}, mz(@rms, 4)
    'Moving Variance', {}, mz(@var, 4)
    'Moving Standard Deviation', {}, mz(@std, 4)
    'Median Filter', {'WindowLength', '3'}, mz(@median, 3)
    'Mean', {'run', 'on'}, cum(@mean)
    'Variance', {'run', 'on'}, cum(@var)
    'Standard Deviation', {'run', 'on'}, cum(@std)
    'RMS', {'run', 'on'}, cum(@rms)
    'Maximum', {'run', 'on'}, cum(@max)
    'Minimum', {'run', 'on'}, cum(@min)
    'Zero Crossing', {}, [0; cumsum(w(1:end - 1) .* w(2:end) < 0)]
    };
for k = 1:size(c, 1)
    y = through(c{k, 1}, c{k, 2}); assert(max(abs(y - c{k, 3})) < 1e-10, '%s: %g', c{k, 1}, max(abs(y - c{k, 3})));
end

%% Adaptive filter finds an unknown one
new_system('lm'); add_block('built-in/RandomNumber', 'lm/n', 'SampleTime', '1'); add_block('built-in/DiscreteFir', 'lm/f', 'Coefficients', '[0.5 -0.3 0.2]', 'SampleTime', '1');
add_block('dsp/LMS Filter', 'lm/l', 'L', '3', 'mu', '0.05'); for k = 1:3, add_block('built-in/Outport', sprintf('lm/o%d', k)); end
add_line('lm', {'n/1', 'n/1', 'f/1', 'l/1', 'l/2', 'l/3'}, {'f/1', 'l/1', 'l/2', 'o1/1', 'o2/1', 'o3/1'});
for al = {'LMS', 'Normalized LMS'}
    set_param('lm/l', 'Algo', al{1}); o = sim('lm', 'StopTime', '900'); y = o.yout{3}.Values.Data; near(y(end, :), [0.5 -0.3 0.2], 1e-6);
end
close_system('lm', 0);

%% Control
new_system('ct'); add_block('built-in/Step', 'ct/u', 'Time', '0'); add_block('cst/LTI System', 'ct/p', 'sys', 'G'); add_block('built-in/Outport', 'ct/y');
add_line('ct', 'u/1', 'p/1'); add_line('ct', 'p/1', 'y/1');
G = tf(2, [1 3 2]); o = sim('ct', 'StopTime', '4', 'RelTol', '1e-9', 'AbsTol', '1e-10'); t = o.yout{1}.Values.Time; near(o.yout{1}.Values.Data, 1 - 2 * exp(-t) + exp(-2 * t), 1e-7);
G = ss(0.5, 1, 1, 0, 0.1); o = sim('ct', 'StopTime', '1'); near(o.yout{1}.Values.Data, 2 * (1 - 0.5 .^ (0:10)'), 1e-9);
set_param('ct/p', 'IC', '3'); o = sim('ct', 'StopTime', '0'); near(o.yout{1}.Values.Data, 3, 0); set_param('ct/p', 'IC', '[]');
G = 5; o = sim('ct', 'StopTime', '1'); near(o.yout{1}.Values.Data(end), 5, 0);
G = tf(1, [1 1], 'InputDelay', 1); try, sim('ct'); error('no'); catch e, assert(contains(e.message, 'Transport Delay')); end
close_system('ct', 0);
for m = {'Butterworth', 'Chebyshev I', 'Chebyshev II', 'Elliptic'}
    new_system('af'); add_block('built-in/Constant', 'af/u'); add_block('dsp/Analog Filter Design', 'af/p', 'method', m{1}, 'N', '3', 'Wlo', '10'); add_block('built-in/Outport', 'af/y');
    add_line('af', 'u/1', 'p/1'); add_line('af', 'p/1', 'y/1'); o = sim('af', 'StopTime', '10', 'RelTol', '1e-7'); near(o.yout{1}.Values.Data(end), 1, 1e-4); close_system('af', 0);
end

%% Kalman filter against its equations, and its gain against kalman
A = [1 0.1; 0 1]; B = [0.005; 0.1]; C = [1 0]; Q = 0.01 * eye(2); R = 0.5;
assignin('base', 'm', struct('A', A, 'B', B, 'C', C, 'Q', Q, 'R', R));
yy = 0.3 * T + w; uu = sin(T); assignin('base', 'sy', [T yy]); assignin('base', 'su', [T uu]);
new_system('kf'); add_block('built-in/FromWorkspace', 'kf/u', 'VariableName', 'su', 'SampleTime', '1'); add_block('built-in/FromWorkspace', 'kf/y', 'VariableName', 'sy', 'SampleTime', '1');
add_block('cst/Kalman Filter', 'kf/k', 'A', 'm.A', 'B', 'm.B', 'C', 'm.C', 'Q', 'm.Q', 'R', 'm.R', 'P0', '2'); add_block('built-in/Outport', 'kf/x');
add_line('kf', {'u/1', 'y/1', 'k/1'}, {'k/1', 'k/2', 'x/1'}); o = sim('kf', 'StopTime', '40');
xh = [0; 0]; P = 2 * eye(2); X = zeros(41, 2);
for k = 1:41
    K = P * C' / (C * P * C' + R); xc = xh + K * (yy(k) - C * xh); X(k, :) = xc';
    xh = A * xc + B * uu(k); P = A * (P - K * C * P) * A' + Q;
end
near(o.yout{1}.Values.Data, X, 1e-10); close_system('kf', 0);

%% Modulation
near(qammod(0:15, 16), [-3+3i -3+1i -3-3i -3-1i -1+3i -1+1i -1-3i -1-1i 3+3i 3+1i 3-3i 3-1i 1+3i 1+1i 1-3i 1-1i], 0);
near(pskmod(0:3, 4, pi / 4), exp(1i * (pi / 4 + pi / 2 * [0 1 3 2])), 1e-15);
for m = [2 4 8 16 32 64 128 256]
    x = 0:m - 1; p = qammod(x, m); assert(numel(unique(round(p, 6))) == m && isequal(qamdemod(p, m), x));
    assert(isequal(pskdemod(pskmod(x, m), m), x) && isequal(pamdemod(pammod(x, m), m), x));
    near(mean(abs(qammod(x, m, 'UnitAveragePower', true)) .^ 2), 1, 1e-12);
end
near(mean(abs(qammod(0:31, 32)) .^ 2), 20, 1e-12); near(mean(abs(qammod(0:127, 128)) .^ 2), 82, 1e-12);
b = [1 0 1 1 0 0 0 1]'; assert(isequal(qamdemod(qammod(b, 16, 'InputType', 'bit'), 16, 'OutputType', 'bit'), b));
assert(isequal(de2bi(6), [0 1 1]) && isequal(de2bi(6, 4, 'left-msb'), [0 1 1 0]) && bi2de([0 1 1]) == 6);
[n, r] = biterr([0 3 2], [1 0 2]); assert(n == 3 && r == 0.5); [n, r] = symerr([1 2 3], [1 0 0]); assert(n == 2 && abs(r - 2 / 3) < 1e-15);
near(berawgn(6, 'psk', 2), erfc(sqrt(10 ^ 0.6)) / 2, 1e-12); near(berawgn(6, 'qam', 4), berawgn(6, 'psk', 4), 1e-12);
new_system('cm'); add_block('comm/Random Integer Generator', 'cm/s', 'M', '4'); add_block('comm/M-PSK Modulator Baseband', 'cm/m', 'M', '4', 'Ph', 'pi/4');
add_block('comm/AWGN Channel', 'cm/n', 'EbNodB', '4', 'bitsPerSym', '2'); add_block('comm/M-PSK Demodulator Baseband', 'cm/d', 'M', '4', 'Ph', 'pi/4');
add_block('comm/Error Rate Calculation', 'cm/e'); add_block('built-in/Outport', 'cm/y'); add_line('cm', {'s/1', 'm/1', 'n/1', 'd/1', 's/1', 'e/1'}, {'m/1', 'n/1', 'd/1', 'e/2', 'e/1', 'y/1'});
o = sim('cm', 'StopTime', '19999'); y = o.yout{1}.Values.Data(end, :); q = erfc(sqrt(10 ^ 0.4)) / 2;
assert(y(3) == 20000 && abs(y(1) - (2 * q - q ^ 2)) < 0.004); close_system('cm', 0);

%% Flip-flops
clk = [0 1 1 0 1 0 1 1]; assignin('base', 'sc', [(0:7)' clk']); assignin('base', 'sd', [(0:7)' [1 1 0 0 0 1 1 0]']); assignin('base', 'sk', [(0:7)' [0 0 1 1 1 1 1 0]']);
f = {'D Flip-Flop', {'sd', 'sc', '1'}, [0 1 1 1 0 0 1 1]; 'J-K Flip-Flop', {'sd', 'sc', 'sk'}, [0 0 0 0 0 1 1 1]; 'D Latch', {'sd', 'sc'}, [0 1 0 0 0 0 1 0]; 'S-R Flip-Flop', {'sd', 'sk'}, [1 1 0 0 0 0 0 0]};
for k = 1:4
    new_system('ff'); add_block(['x/' f{k, 1}], 'ff/f'); add_block('built-in/Outport', 'ff/q'); add_block('built-in/Outport', 'ff/n');
    for j = 1:numel(f{k, 2})
        if j == 3 && k == 1, add_block('built-in/Constant', 'ff/i3'); else, add_block('built-in/FromWorkspace', sprintf('ff/i%d', j), 'VariableName', f{k, 2}{j}, 'SampleTime', '1'); end
        add_line('ff', sprintf('i%d/1', j), sprintf('f/%d', j));
    end
    add_line('ff', 'f/1', 'q/1'); add_line('ff', 'f/2', 'n/1'); o = sim('ff', 'StopTime', '7');
    assert(isequal(double(o.yout{1}.Values.Data)', f{k, 3}), '%s', f{k, 1}); assert(all(o.yout{1}.Values.Data ~= o.yout{2}.Values.Data)); close_system('ff', 0);
end

%% Pictures at the end
new_system('sp'); add_block('built-in/Sin', 'sp/s', 'Frequency', '2*pi*50', 'SampleTime', '1/1000'); add_block('dsp/Spectrum Analyzer', 'sp/Spectrum'); add_block('dsp/Array Plot', 'sp/Array');
add_line('sp', 's/1', 'Spectrum/1'); add_line('sp', 's/1', 'Array/1'); sim('sp', 'StopTime', '2'); sim('sp', 'StopTime', '2');
h = findobj('Type', 'figure', 'Name', 'Spectrum'); assert(numel(h) == 1); l = findobj(h, 'Type', 'line'); [~, k] = max(l.YData); assert(abs(l.XData(k) - 50) < 2);
close all; close_system('sp', 0);

% Every block survives a file.
new_system('all_'); n = {'dsp/Biquad Filter', 'dsp/Buffer', 'cst/LTI System', 'comm/AWGN Channel', 'x/D Flip-Flop', 'dsp/Moving Average'};
for k = 1:numel(n), add_block(n{k}, sprintf('all_/b%d', k)); end
set_param('all_/b2', 'N', '9'); p = [tempname '.slx']; save_system('all_', p); [~, q] = fileparts(p); close_system(q, 0); load_system(p);
assert(strcmp(get_param([q '/b2'], 'N'), '9')); assert(isequal(sort(get_param(q, 'Blocks')), sort(arrayfun(@(k) sprintf('b%d', k), (1:6)', 'UniformOutput', false)))); close_system(q, 0); delete(p);

function chain(c, stop)
    new_system('rt'); add_block('built-in/DigitalClock', 'rt/c', 'SampleTime', '1'); last = 'c';
    for k = 1:2:numel(c), add_block(char(c{k}), sprintf('rt/b%d', k), c{k + 1}{:}); add_line('rt', [last '/1'], sprintf('b%d/1', k)); last = sprintf('b%d', k); end
    add_block('built-in/Outport', 'rt/y'); add_line('rt', [last '/1'], 'y/1'); set_param('rt', 'StopTime', num2str(stop));
end
function y = through(name, p)
    new_system('th'); add_block('built-in/FromWorkspace', 'th/w', 'VariableName', 'sg', 'SampleTime', '1'); add_block(['dsp/' name], 'th/b', p{:}); add_block('built-in/Outport', 'th/y');
    add_line('th', 'w/1', 'b/1'); add_line('th', 'b/1', 'y/1'); o = sim('th', 'StopTime', '40'); y = double(o.yout{1}.Values.Data); close_system('th', 0);
end

% A pulse counted in samples; its sample time does not matter when it is based on time.
new_system('pg'); set_param('pg', 'SaveFormat', 'Array', 'Solver', 'FixedStepDiscrete', 'FixedStep', '0.1');
add_block('simulink/Sources/Pulse Generator', 'pg/p', 'PulseType', 'Sample based', 'Period', '5', 'PulseWidth', '2', 'PhaseDelay', '3', 'SampleTime', '0.1');
add_block('built-in/Outport', 'pg/y'); add_line('pg', 'p/1', 'y/1');
o = sim('pg', 'StopTime', '2'); k = (0:20)'; assert(isequal(o.yout, double(k >= 3 & mod(k - 3, 5) < 2)));
set_param('pg/p', 'PulseType', 'Time based', 'Period', '1', 'PulseWidth', '30', 'PhaseDelay', '0', 'SampleTime', '7');
o = sim('pg', 'StopTime', '2'); assert(isequal(o.yout, double(mod(k, 10) < 3)));
close_system('pg', 0);
