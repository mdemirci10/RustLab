% Radar functions, phased array objects, tracking filters and blocks, against closed forms and independent methods.
near = @(a, b, tol) assert(isequal(size(a), size(b)) && max(abs(a(:) - b(:))) <= tol, 'off by %g', max(abs(a(:) - b(:))));
bad = @(f, id) assert(strcmp(caught(f), id), '%s', caught(f));
c = physconst('LightSpeed'); assert(c == 299792458);

%% Conversions
near(freq2wavelen(3e8), c / 3e8, 1e-15); near(wavelen2freq(freq2wavelen([1e9 2e9])), [1e9 2e9], 1e-6); near(range2time(time2range(3e-5)), 3e-5, 1e-18);
near(range2bw(150), c / 300, 1e-6); near(beat2range(range2beat([1e3; 2e3], 1e12), 1e12), [1e3; 2e3], 1e-9); near(beat2range([1e4 -2e4], 1e12), c * 1.5e4 / 1e12 / 2, 1e-9);
near(dop2speed(speed2dop(30, 0.1), 0.1), 30, 1e-12); near(speed2dop(30, 0.1), 300, 1e-12);
near(stretchfreq2rng(2e3, 2e9, 5000), 4850.1, 0.01);
near(fspl(1000, 0.03), 20 * log10(4 * pi * 1000 / 0.03), 1e-12); near(fspl(1e-3, 1), 0, 0);
near(noisepow(1e6), 1.380649e-23 * 290 * 1e6, 1e-22); near(noisepow(1e6, 3, 300), 1.380649e-23 * 300 * 1e6 * 10 ^ 0.3, 1e-21); near(systemp(3), 290 * 10 ^ 0.3, 1e-10);

%% Radar equation: the three forms agree with it and with one another
l = 0.03; s0 = 1e5 * 2e-6 * 10 ^ 8 * l ^ 2 * 2 / ((4 * pi) ^ 3 * 5e4 ^ 4 * 1.380649e-23 * 290);
near(radareqsnr(l, 5e4, 1e5, 2e-6, 'RCS', 2, 'Gain', 40), 10 * log10(s0), 1e-9);
near(radareqpow(l, 5e4, 10 * log10(s0), 2e-6, 'RCS', 2, 'Gain', 40), 1e5, 1e-4); near(radareqrng(l, 10 * log10(s0), 1e5, 2e-6, 'RCS', 2, 'Gain', 40), 5e4, 1e-5);
near(radareqrng(l, 10 * log10(s0), 1e5, 2e-6, 'RCS', 2, 'Gain', 40, 'km'), 50, 1e-8);
near(radareqsnr(l, 5e4, 1e5, 2e-6, 'Gain', [40 30], 'Loss', 3) - radareqsnr(l, 5e4, 1e5, 2e-6, 'Gain', 35), -3, 1e-9);

%% Detection: Albersheim's worked value, Shnidman near the exact curves, thresholds
near(albersheim(0.9, 1e-6), 13.1145, 1e-4); near(albersheim(0.9, 1e-6, 10), 4.9904, 0.1);
near(npwgnthresh(0.01, 1, 'real'), 7.3335, 1e-3); near(npwgnthresh(1e-6), 10 * log10(-log(1e-6)), 1e-9);
near(marcumq(0, 2), exp(-2), 1e-12); near(marcumq(2, 0), 1, 1e-12); f = @(x) x .* exp(-(x .^ 2 + 4) / 2) .* besseli(0, 2 * x); near(marcumq(2, 3), integral(f, 3, 30), 1e-8);
for k = 1:2
    n = [1 10]; n = n(k); p = rocsnr(shnidman(0.9, 1e-6, n), 'SignalType', 'NonfluctuatingNoncoherent', 'NumPulses', n, 'MinPfa', 1e-6, 'MaxPfa', 1e-5, 'NumPoints', 2); near(p(1), 0.9, 0.05);
end
[pd, pfa] = rocsnr(13, 'SignalType', 'Swerling1', 'MinPfa', 1e-8, 'MaxPfa', 1e-2, 'NumPoints', 7); near(pd, pfa .^ (1 / (1 + 10 ^ 1.3)), 1e-6);
[pd, snr] = rocpfa(1e-6, 'MinSNR', 0, 'MaxSNR', 13.1145, 'NumPoints', 2, 'SignalType', 'NonfluctuatingNoncoherent'); near(pd(2), 0.9, 0.01);
near(pulsint([3 4i; 3 4]), [sqrt(18); 5 * sqrt(1)] .* [sqrt(25 / 18); 1], 1e-12); near(pulsint([1 2; 3 4], 'coherent'), [3; 7], 1e-12);

%% Rain and fog: coefficients of ITU-R P.838-3
[k, a] = raincoef_([10 30]); near(k, [0.01217 0.2403; 0.01129 0.2291], 6e-5); near(a, [1.2571 0.9485; 1.2156 0.9129], 6e-5);
assert(rainpl(1e4, 30e9, 50) > rainpl(1e4, 10e9, 50)); near(rainpl(1e4, 10e9, 0), 0, 1e-12); assert(fogpl(1e4, 30e9, 15, 0.5) > 0);

%% Directions
near(azel2phitheta([30; 0]), [0; 30], 1e-9); near(phitheta2azel(azel2phitheta([30 -40; 20 10])), [30 -40; 20 10], 1e-9); near(uv2azel(azel2uv([30 -40; 20 10])), [30 -40; 20 10], 1e-9);
[r, a] = rangeangle([1000; 2000; 50], [100; 100; 10]); near([r; a], [norm([900 1900 40]); atan2d(1900, 900); asind(40 / norm([900 1900 40]))], 1e-9);
near(radialspeed([100; 0; 0], [-10; 5; 0]), 10, 1e-12);

%% Arrays: steering, weights and directions of arrival
p = (0:9) * 0.5; s = steervec(p, 30); near(s, exp(1i * pi * (0:9).' * sind(30)), 1e-12); w = cbfweights(p, 30); near(w' * s, 1, 1e-12);
near(abs(arrayfactor(p, [30 0], w)), abs([1; sum(conj(w))]), 1e-12);
R = sensorcov(p, [30 -20], db2pow(-10), [1 0.5]); near(R, s * s' + 0.5 * steervec(p, -20) * steervec(p, -20)' + 0.1 * eye(10), 1e-12);
v = mvdrweights(p, 10, R); near(v' * steervec(p, 10), 1, 1e-12); near(v, (R \ steervec(p, 10)) / (steervec(p, 10)' / R * steervec(p, 10)), 1e-12);
assert(real(v' * R * v) < real(cbfweights(p, 10)' * R * cbfweights(p, 10)));
C = steervec(p, [10 40]); v = lcmvweights(C, [1; 0], R); near(C' * v, [1; 0], 1e-12);
near(sort(rootmusicdoa(R, 2)), [-20 30], 1e-6); near(sort(espritdoa(R, 2)), [-20 30], 1e-6); near(sort(musicdoa(R, 2)), [-20 30], 1e-9);
near(sum(taylorwin(32) > 0), 32, 0); near(taylorwin(9), flip(taylorwin(9)), 1e-12);

%% Polynomials with complex coefficients, and shifts along one dimension
near(roots(poly([2i 1 0.5 - 1i 0])), [2i; 0.5 - 1i; 1; 0], 1e-9); near(polyder([1i 2 3]), [2i 2], 0); near(polyint([2i 1]), [1i 1 0], 0); near(fftshift([1 2; 3 4], 2), [2 1; 4 3], 0);

%% Ambiguity function of a rectangular pulse: a triangle in delay, a sinc in Doppler
x = ones(100, 1); [m, d] = ambgfun(x, 1e6, 1e3, 'Cut', 'Doppler'); near(m(:), max(0, 1 - abs(d(:)) / 1e-4), 1e-9);
[m, f] = ambgfun(x, 1e6, 1e3, 'Cut', 'Delay'); k = abs(f) < 5e4; t = f(k) * 1e-4; near(m(k), abs(sinc(t)) ./ abs(sinc(f(k) * 1e-6)), 1e-6);

%% Waveforms and the matched filter: the peak is the energy, the gain the product of time and bandwidth
w = phased.LinearFMWaveform('SampleRate', 4e6, 'PulseWidth', 5e-5, 'PRF', 5e3, 'SweepBandwidth', 2e6); x = w(); assert(isequal(size(x), [800 1]) && all(x(201:end) == 0));
near(abs(x(1:200)), ones(200, 1), 1e-12); near(unwrap(angle(x(1:200))), pi * 2e6 / 5e-5 * ((0:199).' / 4e6) .^ 2, 1e-8);
h = getMatchedFilter(w); near(h, conj(flip(x(1:200))), 1e-12); mf = phased.MatchedFilter('Coefficients', h); y = mf(x); [m, k] = max(abs(y)); assert(k == 200); near(m, 200, 1e-9);
near(nnz(abs(y) > m / 2) / 4e6, 1.2 / 2e6, 1.6e-7);
rng(1); n = complex(randn(5e4, 1), randn(5e4, 1)); mf = phased.MatchedFilter('Coefficients', h); near(10 * log10(mean(abs(mf(n)) .^ 2) / mean(abs(n) .^ 2)), 10 * log10(200), 0.3);
w = phased.RectangularWaveform('SampleRate', 1e6, 'PulseWidth', 1e-5, 'PRF', [1e4 2e4], 'NumPulses', 3); x = w(); near(numel(x), 250, 0); near(find(diff([0; real(x)]) > 0), [1; 101; 151], 0); near(numel(w()), 200, 0);
w = phased.PhaseCodedWaveform('SampleRate', 1e6, 'Code', 'Barker', 'NumChips', 13, 'ChipWidth', 1e-6, 'PRF', 1e4); x = w(); a = abs(xcorr(x(1:13))); near(sort(a(a > 0.5)).', [ones(1, 12) 13], 1e-9);
w = phased.PhaseCodedWaveform('SampleRate', 1e6, 'Code', 'Zadoff-Chu', 'NumChips', 7, 'ChipWidth', 1e-6, 'PRF', 1e4); x = w(); x = x(1:7); near(abs(ifft(abs(fft(x)) .^ 2)), [7; zeros(6, 1)], 1e-9);
w = phased.FMCWWaveform('SampleRate', 1e6, 'SweepTime', 1e-3, 'SweepBandwidth', 1e5, 'NumSweeps', 2); near(numel(w()), 2000, 0);

%% Elements and arrays
a = phased.ULA(4, 0.5); near(getElementPosition(a), [0 0 0 0; -0.75 -0.25 0.25 0.75; 0 0 0 0], 1e-12); assert(getNumElements(phased.URA([3 2])) == 6);
e = phased.CosineAntennaElement; near(e(3e8, [0 60; 0 0]), [1; 0.5 ^ 1.5], 1e-12);
sv = phased.SteeringVector('SensorArray', a, 'PropagationSpeed', c); near(sv(c, [30; 0]), exp(1i * pi * (-1.5:1.5).' * 0.5), 1e-12);
near(getElementPosition(phased.UCA(5, 0.5)), 0.5 * [cosd(-144:72:144); sind(-144:72:144); zeros(1, 5)], 1e-12);

%% Transmitter, channel, target and receiver: the received power is that of the radar equation
fc = 1e9; fs = 1e6; r = 100 * c / fs / 2; x = [ones(10, 1); zeros(390, 1)];
tx = phased.Transmitter('PeakPower', 5000, 'Gain', 30); ch = phased.FreeSpace('SampleRate', fs, 'OperatingFrequency', fc, 'TwoWayPropagation', true); tg = phased.RadarTarget('MeanRCS', 2, 'OperatingFrequency', fc);
y = tg(ch(tx(x), [0; 0; 0], [r; 0; 0], [0; 0; 0], [0; 0; 0])); k = find(abs(y) > 1e-9 * max(abs(y)));
near([k(1) k(end)], [101 110], 0); l = c / fc; near(10 * log10(abs(y(105)) ^ 2), 10 * log10(5000 * 1e3 * l ^ 2 * 2 / ((4 * pi) ^ 3 * r ^ 4)), 1e-6);
ch = phased.FreeSpace('SampleRate', 1e6, 'OperatingFrequency', fc); y = ch(ones(1000, 1), [0; 0; 0], [0; 1e3; 0], [0; 0; 0], [0; -30; 0]); f = diff(unwrap(angle(y(100:900)))) * 1e6 / (2 * pi); near(mean(f), 30 / l, 1);
ch = phased.TwoRayChannel('SampleRate', 1e8, 'OperatingFrequency', fc); y = ch(ones(2000, 1), [0; 0; 10], [1000; 0; 5], [0; 0; 0], [0; 0; 0]); d = [norm([1000 5]) norm([1000 15])]; near(abs(y(1000)), abs(sum([1 -1] .* l ./ (4 * pi * d) .* exp(-2i * pi * d / l))), 1e-9);
for m = {'Swerling1', 'Swerling3'}
    tg = phased.RadarTarget('MeanRCS', 1, 'Model', m{1}, 'OperatingFrequency', fc, 'SeedSource', 'Property', 'Seed', 5); g = 4 * pi / l ^ 2; s = zeros(1, 4000); for k = 1:4000, s(k) = abs(tg(1, true)) ^ 2 / g; end
    near([mean(s) var(s)], [1 1 / (1 + strcmp(m{1}, 'Swerling3'))], 0.1);
end
rx = phased.ReceiverPreamp('Gain', 20, 'NoiseFigure', 3, 'SampleRate', 1e6, 'SeedSource', 'Property', 'Seed', 1); y = rx(zeros(2e4, 1)); near(mean(abs(y) .^ 2) / (100 * noisepow(1e6, 3)), 1, 0.03);
pl = phased.Platform([0; 0; 0], [10; 0; -1]); [p0, v0] = pl(2); [p1, v1] = pl(2); near([p0 p1 v1], [0 20 10; 0 0 0; 0 -2 -1], 1e-12);
tv = phased.TimeVaryingGain('RangeLoss', [0; 20], 'ReferenceLoss', 0); near(tv([1; 1]), [1; 10], 1e-12);

%% Radiator and collector: gains of the array towards a direction
a = phased.ULA(4, l / 2); s = phased.Collector('Sensor', a, 'OperatingFrequency', fc); y = s([1; 2], [30; 0]); near(y, [1; 2] * exp(1i * pi * (-1.5:1.5) * 0.5), 1e-9);
s = phased.Radiator('Sensor', a, 'OperatingFrequency', fc); y = s([1; 2], [0 30; 0 0]); assert(isequal(size(y), [2 2])); near(abs(y(:, 1)), [4; 8], 1e-9); near(abs(y(:, 2)), [0; 0], 1e-9);

%% CFAR: the rate of false alarms in noise, and the levels of all methods
rng(7); x = -log(rand(4e4, 1));
for m = {'CA', 'GOCA', 'SOCA', 'OS'}
    d = phased.CFARDetector('Method', m{1}, 'NumTrainingCells', 16, 'NumGuardCells', 2, 'Rank', 12, 'ProbabilityFalseAlarm', 0.02); near(mean(d(x, 20:39980)), 0.02, 0.003);
end
d = phased.CFARDetector2D('TrainingBandSize', 3, 'GuardBandSize', 1, 'ProbabilityFalseAlarm', 0.02, 'ThresholdOutputPort', true); x = reshape(x, 200, 200); [i, j] = ndgrid(5:196, 5:196); [y, t] = d(x, [i(:) j(:)].'); near(mean(y), 0.02, 0.003); assert(all(y == (x(sub2ind(size(x), i(:), j(:))) > t)));

%% Range and Doppler of a moving target
fs = 5e6; prf = 1e4; w = phased.LinearFMWaveform('SampleRate', fs, 'PulseWidth', 1e-5, 'PRF', prf, 'SweepBandwidth', 2e6, 'NumPulses', 64); x = w(); fd = 1875; t = (0:numel(x) - 1).' / fs;
y = [zeros(150, 1); x(1:end - 150)] .* exp(2i * pi * fd * t); rd = phased.RangeDopplerResponse('SampleRate', fs, 'DopplerOutput', 'Speed', 'OperatingFrequency', fc, 'PRFSource', 'Property', 'PRF', prf);
[z, rr, vv] = rd(reshape(y, [], 64), getMatchedFilter(w)); [~, k] = max(abs(z(:))); [i, j] = ind2sub(size(z), k); near(rr(i), 150 * c / fs / 2, 31); near(vv(j), fd * l / 2, prf / 64 * l / 2);
sp = phased.StretchProcessor('SampleRate', fs, 'PulseWidth', 1e-5, 'PRF', prf, 'SweepSlope', 2e11, 'ReferenceRange', 4500, 'RangeSpan', 1500); y = sp(reshape(y, [], 64)); y = y(:, 1); k = find(abs(y) > 0.5); f = mean(diff(unwrap(angle(y(k))))) * fs / (2 * pi); near(stretchfreq2rng(f, 2e11, 4500), 150 * c / fs / 2, 5);

%% Beamformers and directions of arrival
a = phased.ULA(10, l / 2); rng(3); n = 1000; s = [exp(1i * 0.3 * (1:n)).' 5 * complex(randn(n, 1), randn(n, 1))]; co = phased.Collector('Sensor', a, 'OperatingFrequency', fc); x = co(s, [20 -35; 0 0]) + 0.1 * complex(randn(n, 10), randn(n, 10));
b = phased.PhaseShiftBeamformer('SensorArray', a, 'OperatingFrequency', fc, 'Direction', [20; 0], 'WeightsOutputPort', true); [y1, w1] = b(x); b = phased.MVDRBeamformer('SensorArray', a, 'OperatingFrequency', fc, 'Direction', [20; 0], 'WeightsOutputPort', true); [y2, w2] = b(x);
sv = phased.SteeringVector('SensorArray', a); v = sv(fc, [20; 0]); near([w1 w2]' * v, [1; 1], 1e-9); assert(mean(abs(y2 - s(:, 1)) .^ 2) < 0.1 * mean(abs(y1 - s(:, 1)) .^ 2) && mean(abs(y2 - s(:, 1)) .^ 2) < 0.02);
x = co(s .* [1 0.14], [20 -35; 0 0]) + 0.1 * complex(randn(n, 10), randn(n, 10));
for m = {@phased.BeamscanEstimator, @phased.MVDREstimator, @phased.MUSICEstimator}, d = m{1}('SensorArray', a, 'OperatingFrequency', fc, 'NumSignals', 2, 'DOAOutputPort', true); [y, q] = d(x); near(sort(q(1, :)), [-35 20], 1.01); end
mt = phased.SumDifferenceMonopulseTracker('SensorArray', a, 'OperatingFrequency', fc); y = co([1; 1], [22.3; 0]); near(mt(y(1, :), 21), 22.3, 0.1);

%% Tracking filters agree on a linear problem, and with the closed form of the first step
rng(2); q = 0.1; R = 4 * eye(2); x0 = [0; 1; 0; -1]; P0 = 10 * eye(4); H = [1 0 0 0; 0 0 1 0];
k1 = trackingKF('MotionModel', '2D Constant Velocity', 'State', x0, 'StateCovariance', P0, 'ProcessNoise', q * eye(2), 'MeasurementNoise', R);
[F, G] = constveljac(x0, 1); G = kron(eye(2), [0.5; 1]); near(constvel([1; 2; 3; 4], 2), [5; 2; 11; 4], 1e-12); near(cvmeas([1; 2; 3; 4]), [1; 3; 0], 1e-12);
hz = @(x) H * x; k2 = trackingEKF(@constvel, hz, x0, 'StateCovariance', P0, 'ProcessNoise', G * q * G.', 'MeasurementNoise', R); k3 = trackingUKF(@constvel, hz, x0, 'StateCovariance', P0, 'ProcessNoise', G * q * G.', 'MeasurementNoise', R, 'Alpha', 0.1);
x = x0; P = P0;
for k = 1:20
    z = [k; -k] + 2 * randn(2, 1); x = F * x; P = F * P * F.' + G * q * G.'; K = P * H.' / (H * P * H.' + R); x = x + K * (z - H * x); P = (eye(4) - K * H) * P;
    predict(k1, 1); y1 = correct(k1, z); predict(k2, 1); y2 = correct(k2, z); predict(k3, 1); y3 = correct(k3, z); near([y1 y2 y3], [x x x], 1e-5);
end
near(k1.StateCovariance, P, 1e-9); near(k3.StateCovariance, P, 1e-5);
C = [4 1 3; 2 0 5; 3 2 2]; pr = assignmunkres(C, 10); near(sum(C(sub2ind([3 3], double(pr(:, 1)), double(pr(:, 2))))), 5, 0);
rng(4); for k = 1:20, C = rand(5); pr = double(assignmunkres(C, 10)); q = perms(1:5); near(sum(C(sub2ind([5 5], pr(:, 1), pr(:, 2)))), min(sum(C(sub2ind([5 5], repmat(1:5, 120, 1), q)), 2)), 1e-12); end

%% Curved measurements: jacobians against differences, and both filters find an object by angle and distance
x = [900; -20; 500; 15; 100; 2]; h = @(x) cvmeas(x, 'spherical', [10; 20; 0], [1; 2; 3], [0 -1 0; 1 0 0; 0 0 1]); J = cvmeasjac(x, 'spherical', [10; 20; 0], [1; 2; 3], [0 -1 0; 1 0 0; 0 0 1]); d = eye(6) * 1e-3; J2 = J; for k = 1:6, J2(:, k) = (h(x + d(:, k)) - h(x - d(:, k))) / 2e-3; end, near(J, J2, 1e-5);
z = cvmeas([1000; 1; 1000; 1; 0; 0], 'spherical'); near(z, [45; 0; 1000 * sqrt(2); sqrt(2)], 1e-9);
rng(5); R = diag([0.1 5] .^ 2); h = @(x) [atan2d(x(3), x(1)); hypot(x(1), x(3))]; Q = kron(eye(2), [0.25 0.5; 0.5 1]) * 0.01;
f = {trackingEKF(@constvel, h, [900; 0; 500; 0], 'StateCovariance', 1e3, 'MeasurementNoise', R, 'ProcessNoise', Q), trackingUKF(@constvel, h, [900; 0; 500; 0], 'StateCovariance', 1e3, 'MeasurementNoise', R, 'ProcessNoise', Q, 'Alpha', 1)};
for k = 1:60, z = h([900 - 5 * k; -5; 500 + 8 * k; 8]) + [0.1; 5] .* randn(2, 1); for i = 1:2, predict(f{i}, 1); correct(f{i}, z); end, end
near([f{1}.State f{2}.State], repmat([600; -5; 980; 8], 1, 2), 5); near(f{1}.State, f{2}.State, 0.5);

%% A tracker of nearest neighbours: two crossing objects, false alarms and a lost object
rng(6); t = trackerGNN('FilterInitializationFcn', @initcvkf, 'ConfirmationThreshold', [3 4], 'DeletionThreshold', [3 3]);
for k = 1:40
    q = {objectDetection(k, [10 * k; 200 - 10 * k] + randn(2, 1)), objectDetection(k, [10 * k; -200 + 10 * k] + randn(2, 1))}; if k > 30, q(2) = []; end
    if mod(k, 7) == 0, q{end + 1} = objectDetection(k, 1e3 * rand(2, 1) + 1e3); end
    [sure, ~, all_] = t(q, k); if k == 25, assert(isequal([sure.TrackID], [1 2])); near([sure.State], [250 250; 10 10; -50 50; -10 10], 3); end
end
assert(isequal([sure.TrackID], 1)); near(sure.State, [400; 10; -200; -10], 3);

%% Blocks give what the objects give
X = zeros(200, 1); X(11:20) = 1 + 0.5i;
y = run('Linear FM Waveform', {'PRF', '1e4', 'PulseWidth', '2e-5', 'NumPulses', '2'}, {}); w = phased.LinearFMWaveform('PulseWidth', 2e-5, 'NumPulses', 2); near(y{1}, w(), 1e-12);
y = run('Rectangular Waveform', {}, {}); w = phased.RectangularWaveform; near(y{1}, w(), 0);
y = run('Phase-Coded Waveform', {'Code', 'Barker', 'NumChips', '5'}, {}); w = phased.PhaseCodedWaveform('Code', 'Barker', 'NumChips', 5); near(y{1}, w(), 0);
y = run('FMCW Waveform', {'SweepDirection', 'Triangle', 'NumSweeps', '2'}, {}); w = phased.FMCWWaveform('SweepDirection', 'Triangle', 'NumSweeps', 2); near(y{1}, w(), 0);
y = run('Transmitter', {'Gain', '10'}, {X}); near(y{1}, X * sqrt(5e4), 1e-9);
y = run('Radiator', {'Sensor', 'phased.ULA(4,0.5)'}, {X, [0; 0]}); near(y{1}, 4 * X, 1e-9);
P = {[0; 0; 0], [3000; 0; 0], [0; 0; 0], [10; 0; 0]}; y = run('Free Space', {}, [{X} P]); w = phased.FreeSpace; near(y{1}, w(X, P{:}), 1e-15);
P{1}(3) = 5; P{2}(3) = 9; y = run('Two-Ray Channel', {}, [{X} P]); w = phased.TwoRayChannel; near(y{1}, w(X, P{:}), 1e-15);
y = run('Radar Target', {'MeanRCS', '3'}, {X}); near(y{1}, X * sqrt(4 * pi * 3 / (c / 3e8) ^ 2), 1e-9);
y = run('Collector', {'Sensor', 'phased.ULA(4,0.5)'}, {X, [20; 0]}); w = phased.Collector('Sensor', phased.ULA(4, 0.5)); near(y{1}, w(X, [20; 0]), 1e-12);
y = run('Receiver Preamp', {'Seed', '3'}, {X}); w = phased.ReceiverPreamp('SeedSource', 'Property', 'Seed', 3); near(y{1}, w(X), 1e-12);
y = run('Motion Platform', {'Velocity', '[1;2;3]', 'T', '0.5'}, {}); near([y{:}], [0 1; 0 2; 0 3], 0);
y = run('Range Angle Calculator', {}, {[3; 4; 0], [0; 0; 0]}); near([y{1}; y{2}], [5; atan2d(4, 3); 0], 1e-12); y = run('Radial Speed', {}, {[10; 0; 0], [-2; 1; 0], [0; 0; 0], [0; 0; 0]}); near(y{1}, 2, 1e-12);
y = run('Matched Filter', {'Coefficients', 'ones(10,1)'}, {X}); near(y{1}, filter(ones(10, 1), 1, X), 1e-12);
y = run('Time Varying Gain', {'RangeLoss', '(1:200)/10'}, {X}); near(y{1}, X .* 10 .^ ((1:200).' / 200), 1e-12);
y = run('Dechirp Mixer', {}, {X, 1i * ones(200, 1)}); near(y{1}, dechirp(X, 1i * ones(200, 1)), 0); y = run('Pulse Integrator', {}, {[X 2 * X]}); near(y{1}, pulsint([X 2 * X]), 1e-12);
y = run('Stretch Processor', {'PRF', '5e3', 'ReferenceRange', '15000'}, {X}); w = phased.StretchProcessor('PRF', 5e3, 'ReferenceRange', 15000); near(y{1}, w(X), 1e-12);
rng(1); u = rand(60, 2); u(30, 1) = 50; y = run('CFAR Detector', {'ProbabilityFalseAlarm', '1e-3'}, {u}); assert(isequal(find(y{1}), 30)); w = phased.CFARDetector('NumTrainingCells', 20, 'ProbabilityFalseAlarm', 1e-3, 'ThresholdOutputPort', true); [~, a] = w(u, 1:60); near(y{2}, a, 1e-12);
u = rand(20); u(10, 11) = 60; y = run('2-D CFAR Detector', {'ProbabilityFalseAlarm', '1e-3'}, {u}); assert(isequal(find(y{1}), 210)); assert(all(y{2}(:, 1) == 0) && y{2}(4, 4) > 0);
u = X(1:40) * exp(2i * pi * 0.25 * (0:7)); y = run('Range-Doppler Response', {'coefficients', 'ones(10,1)'}, {u}); [~, k] = max(abs(y{1}(:))); [i, j] = ind2sub(size(y{1}), k); near([y{2}(i) y{3}(j)], [10 * c / 2e6 2500], 1e-6);
y = run('Tracking Kalman Filter', {}, {[3; 4]}); w = trackingKF('MotionModel', '2D Constant Velocity', 'StateCovariance', 1e3); predict(w, 1); correct(w, [3; 4]); near(y{1}, w.State, 1e-12);
co = phased.Collector('Sensor', phased.ULA(6, 0.5)); rng(2); u = co(complex(randn(300, 2), randn(300, 2)), [-20 15; 0 0]) + 0.05 * complex(randn(300, 6), randn(300, 6)); A = {'SensorArray', 'phased.ULA(6,0.5)'};
y = run('Steering Vector', A, {[30; 0]}); w = phased.SteeringVector('SensorArray', phased.ULA(6, 0.5)); near(y{1}, w(3e8, [30; 0]), 1e-12);
for m = {'Phase Shift Beamformer', 'MVDR Beamformer'}, y = run(m{1}, [A {'Direction', '[15;0]'}], {u}); s = w(3e8, [15; 0]); near(y{2}' * s, 1, 1e-9); near(y{1}, u * conj(y{2}), 1e-9); end
for m = {'Beamscan Spectrum', 'MVDR Spectrum', 'MUSIC Spectrum'}, y = run(m{1}, [A {'NumSignals', '2'}], {u}); assert(numel(y{1}) == 181); near(sort(y{2}(1, :)), [-20 15], 2.01); end
for m = {'Root MUSIC DOA', 'ESPRIT DOA'}, y = run(m{1}, {'NumSignals', '2'}, {u}); near(sort(y{1}(:)).', asind(sind([-20 15]) * 3e8 / c), 0.3); end
y = run('Sum-Difference Monopulse', A, {co(1, [22; 0]), [20; 0]}); near(y{1}(1), 22, 0.2);

%% Wrong settings are named, and code generation refuses these blocks
s = caught(@() run('CFAR Detector', {'NumTrainingCells', '3'}, {ones(60, 1)})); assert(contains(s, 'CFAR') || contains(s, 'cells'), '%s', s);
bad(@() albersheim(2, 1e-6), 'phased:detection:Probability'); bad(@() step(phased.CFARDetector('NumTrainingCells', 40), 1), 'phased:CFAR:Size');
build('Matched Filter', {}, {X}); set_param('one', 'Solver', 'ode4', 'FixedStep', '1'); s = caught(@() rtwbuild('one')); assert(contains(s, "a block of type 'MatchedFilter' is not supported"), '%s', s); close_system('one', 0);

function build(kind, p, u)
    if bdIsLoaded('one'), close_system('one', 0); end
    new_system('one'); add_block(['radar/' kind], 'one/b', p{:}); n = get_param('one/b', 'Ports'); assert(n(1) == numel(u), '%s has %d inputs', kind, n(1));
    for k = 1:n(1), add_block('built-in/Constant', sprintf('one/u%d', k), 'Value', mat2str(u{k}, 17), 'VectorParams1D', 'off', 'SampleTime', '1'); add_line('one', sprintf('u%d/1', k), sprintf('b/%d', k)); end
    for k = 1:n(2), add_block('built-in/Outport', sprintf('one/y%d', k)); add_line('one', sprintf('b/%d', k), sprintf('y%d/1', k)); end
end
function y = run(kind, p, u)
    % Outputs of the first step; of the platform at two steps.
    build(kind, p, u); q = strcmp(kind, 'Motion Platform'); o = sim('one', 'StopTime', num2str(0.5 * q)); y = cell(1, o.yout.numElements);
    for k = 1:numel(y), d = o.yout{k}.Values.Data; if q, y{k} = squeeze(d(end, :)).'; if k == 2, y{k} = d(1, :).'; end, elseif ndims(d) == 3, y{k} = d(:, :, 1); else, y{k} = d(1, :).'; end, end
    if q, y = {o.yout{1}.Values.Data(1, :).', y{1}}; if ~isequal(o.yout{2}.Values.Data(end, :), [1 2 3]), y = {}; end, y{2} = y{2} * 2; end
    close_system('one', 0);
end
function id = caught(f)
id = 'no error'; try, f(); catch e, id = e.identifier; if contains(id, {'RustLab', 'RTW'}), id = e.message; end, end
end
