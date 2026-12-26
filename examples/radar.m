% A pulse-Doppler radar that finds the range, the speed and the direction of two aircraft in
% noise, from the waveform to the detections.
c = physconst('LightSpeed');
fc = 10e9;  lambda = c/fc;              % X band
fs = 5e6;  prf = 1e4;  pulses = 64;     % unambiguous to 15 km and +-75 m/s
rng(1)

%% Can they be seen? The radar equation, with all pulses added in phase
power = 5000;  gain = 30;  tau = 1e-5;
snr = radareqsnr(lambda, [6000; 9000], power, tau, 'Gain', [gain 10*log10(8)], 'Ts', systemp(4));
fprintf('Signal to noise with one pulse: %.1f and %.1f dB, with %d pulses %.1f dB more\n', ...
    snr, pulses, 10*log10(pulses))
fprintf('Needed for Pd = 0.9 at Pfa = 1e-6: %.1f dB\n', albersheim(0.9, 1e-6))

%% The parts of the radar
wave = phased.LinearFMWaveform('SampleRate', fs, 'PulseWidth', tau, 'PRF', prf, 'SweepBandwidth', 2.5e6);
array = phased.ULA(8, lambda/2);
transmitter = phased.Transmitter('PeakPower', power, 'Gain', gain);
channel = phased.FreeSpace('SampleRate', fs, 'OperatingFrequency', fc, 'TwoWayPropagation', true);
target = phased.RadarTarget('MeanRCS', [1 1], 'OperatingFrequency', fc);
collector = phased.Collector('Sensor', array, 'OperatingFrequency', fc);
receiver = phased.ReceiverPreamp('Gain', 0, 'NoiseFigure', 4, 'SampleRate', fs, 'SeedSource', 'Property', 'Seed', 1);

%% Two aircraft
place = [6000*[cosd(12); sind(12); 0], 9000*[cosd(-20); sind(-20); 0]];
speed = [[-40; 0; 0], [25; 0; 0]];
aircraft = phased.Platform('InitialPosition', place, 'Velocity', speed);

%% Send the pulses one by one; keep samples x elements x pulses
x = wave();  cube = complex(zeros(numel(x), 8, pulses));
for k = 1:pulses
    [p, v] = aircraft(1/prf);
    [~, direction] = rangeangle(p);
    echo = target(channel(transmitter([x x]), [0; 0; 0], p, [0; 0; 0], v));
    cube(:, :, k) = receiver(collector(echo, direction));
end

%% Range and speed, seen by a beam towards the middle of each half
response = phased.RangeDopplerResponse('SampleRate', fs, 'OperatingFrequency', fc, 'DopplerOutput', 'Speed', ...
    'PRFSource', 'Property', 'PRF', prf);
detector = phased.CFARDetector2D('GuardBandSize', [4 2], 'TrainingBandSize', [8 4], 'ProbabilityFalseAlarm', 1e-7);
figure('Name', 'Pulse-Doppler radar')
for look = [12 -20]
    w = cbfweights(getElementPosition(array)/lambda, look);
    beam = squeeze(sum(cube .* reshape(conj(w), 1, []), 2));
    [map, ranges, speeds] = response(beam, getMatchedFilter(wave));
    [i, j] = ndgrid(13:numel(ranges) - 12, 7:pulses - 6);
    level = abs(map).^2;
    hit = detector(level, [i(:) j(:)].');
    cells = sub2ind(size(level), i(hit), j(hit));
    [~, best] = max(level(cells));  [a, b] = ind2sub(size(level), cells(best));
    % The snapshots of this cell over the elements give a finer direction.
    row = squeeze(cube(a:a + numel(getMatchedFilter(wave)) - 1, :, :));
    filtered = sum(row .* flip(getMatchedFilter(wave)), 1);
    snap = reshape(filtered, 8, []) * exp(-2i*pi*speeds(b)*2/lambda*(0:pulses - 1).'/prf);
    finer = phased.SumDifferenceMonopulseTracker('SensorArray', array, 'OperatingFrequency', fc);
    fprintf('Beam at %3d degrees: %d cells detected, strongest at %.2f km, %+.1f m/s, %.1f degrees\n', ...
        look, nnz(hit), ranges(a)/1000, speeds(b), finer(snap.', look + 2))
    subplot(1, 2, 1 + (look < 0))
    imagesc(speeds, ranges/1000, 10*log10(level/max(level(:))), [-20 0]), axis xy
    xlabel('Closing speed (m/s)'), ylabel('Range (km)'), title(sprintf('Beam at %d degrees', look))
end
fprintf('True: 6 km at %+.1f m/s and 9 km at %+.1f m/s\n', 40*cosd(12), -25*cosd(-20))
