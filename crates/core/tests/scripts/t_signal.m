% Signal processing against scipy, documented results and closed forms.
x = [0.3456 0.8216 0.3304 -1.3032 0.9054 0.4464 -0.537 0.5811 0.3646 0.2941 0.0284 0.5467 -0.7365 -0.1629 -0.4821 0.5988 0.0397 -0.2925 -0.7819 -0.2572]';

% windows
near(hamming(5), [0.08 0.54 1 0.54 0.08]); near(hann(4, 'periodic'), [0 0.5 1 0.5]); near(blackman(3), [0 1 0]);
near(bartlett(5), [0 .5 1 .5 0]); near(triang(4), [.25 .75 .75 .25]); near(kaiser(3, 4), [1 / besseli(0, 4), 1, 1 / besseli(0, 4)]);
near(tukeywin(5, 0.5), [0 1 1 1 0]); near(gausswin(3, 2), [exp(-2) 1 exp(-2)]); assert(isequal(rectwin(3), ones(3, 1)));
w = chebwin(64, 60); W = abs(fft(w, 4096)); W = W / W(1); assert(abs(20 * log10(max(W(200:2000))) + 60) < 0.01);

% IIR design: values from scipy
[b, a] = butter(2, 0.5); near(b, [1 2 1] * 0.292893218813452); near(a, [1 0 0.171572875253810]);
[b, a] = butter(3, [0.2 0.5]); near(b, [0.0495329963573 0 -0.148598989072 0 0.148598989072 0 -0.0495329963573]); near(a, [1 -2.12060287663 2.72474920277 -2.28951811808 1.46624653317 -0.565179212308 0.13776130126]);
[b, a] = butter(2, [0.2 0.5], 'stop'); near(b, [0.505001029046 -1.02924350528 1.53442781776 -1.02924350528 0.505001029046]); near(a, [1 -1.40006851617 1.27221493793 -0.65841849439 0.272214937925]);
[b, a] = cheby1(3, 1, 0.4, 'high'); near(b, [0.213956808092 -0.641870424277 0.641870424277 -0.213956808092]); near(a, [1 -0.305458124573 0.523888899306 0.117692559141]);
[b, a] = cheby2(4, 40, 0.3); near(b, [0.0182674240201 -0.00931110053091 0.0256692661222 -0.00931110053091 0.0182674240201]); near(a, [1 -2.65662570903 2.8076073962 -1.36289909564 0.25549932157]);
[b, a] = ellip(4, 1, 40, 0.3); near(b, [0.0353067702747 0.0233748754499 0.0560496263502 0.0233748754499 0.0353067702747]); near(a, [1 -2.32099329049 2.67715548688 -1.5773912625 0.415801560097]);
[b, a] = besself(3, 10); near(b, [0 0 0 1000]); near(a, [1 24.3288079823 246.621207433 1000]);
[b, a] = butter(3, 100, 's'); near(b(end), 1e6); near(a, [1 200 20000 1e6]);
[z, p, k] = ellip(5, 1, 40, 0.3); [s, g] = zp2sos(z, p, k);
[h, w] = freqz(b, a, 16); [b, a] = ellip(5, 1, 40, 0.3); [bb, aa] = sos2tf(s, g); near(bb, b); near(aa, a);
h = 20 * log10(abs(freqz(b, a, 2048))); f = (0:2047) / 2048; assert(abs(min(h(f <= 0.3)) + 1) < 1e-3 && abs(max(h(f > 0.4)) + 40) < 0.01);
[n, w] = buttord(40 / 500, 150 / 500, 3, 60); assert(n == 5 && abs(w - 0.0810) < 5e-5);
[n, w] = buttord([100 200] / 500, [50 250] / 500, 3, 40); assert(n == 8 && all(abs(w - [0.1951 0.4080]) < 5e-5));
assert(cheb1ord(40 / 500, 150 / 500, 3, 60) == 4 && cheb2ord(40 / 500, 150 / 500, 3, 60) == 4 && ellipord(40 / 500, 150 / 500, 3, 60) == 4);
[b, a] = bilinear([1 2], [1 3 4], 10); near(polyval(b, 1) / polyval(a, 1), 0.5);
[b, a] = lp2hp(1, [1 1], 5); near(polyval(b, 5i) / polyval(a, 5i), 1i / (1i + 1));
[b, a] = lp2bp(1, [1 1], 5, 2); near(polyval(b, 5i) / polyval(a, 5i), 1);

% FIR design
b = fir1(20, 0.3); near(sum(b), 1); near(b, fliplr(b));
near(fir1(8, [0.2 0.5]), [-0.00634986743224 -0.0754326001196 -0.138703067947 0.192659623546 0.509081253704 0.192659623546 -0.138703067947 -0.0754326001196 -0.00634986743224]); near(fir1(8, 0.4, 'high'), [0.00600549112832 0.0132832438184 -0.0501065680919 -0.259818300992 0.59513203958 -0.259818300992 -0.0501065680919 0.0132832438184 0.00600549112832]);
near(firls(8, [0 .3 .4 1], [1 1 0 0]), [-0.0667795818773 -0.019727257235 0.121624780617 0.283239486689 0.354625953577 0.283239486689 0.121624780617 -0.019727257235 -0.0667795818773]);
[b, err] = firpm(20, [0 .3 .4 1], [1 1 0 0]); h = abs(freqz(b, 1, 4096)); f = (0:4095) / 4096;
assert(abs(max(abs(h(f <= .3) - 1)) - err) < 1e-3 && abs(max(h(f >= .4)) - err) < 1e-3);
[n, w, be, kind] = kaiserord([1500 2000], [1 0], [0.01 0.1], 8000); assert(n == 36 && strcmp(kind, 'low')); near([w be], [0.4375 3.39532105], 1e-6);

% filtering
[b, a] = butter(2, 0.3);
near(filtfilt(b, a, x), [0.346223509207 0.248988004832 0.0953926931613 0.00506559390868 0.051827828763 0.133594603798 0.191807848777 0.261414911761 0.314087462365 0.289314745143 0.175457558987 -0.00451755103726 -0.171867012787 -0.213100329212 -0.115540925709 -0.0185035418679 -0.0608589496987 -0.205999189566 -0.291316222244 -0.25301056424]);
near(sosfilt(tf2sos(b, a), x), filter(b, a, x)); near(upfirdn([1 2 3], [1 1], 2), [1 1 2 2 3 3]);
near(freqs(1, [1 1], [1 0]), [0.5 - 0.5i, 1]); near(grpdelay([1 2 3 2 1], 1, 8), 2 * ones(8, 1)); near(impz(1, [1 -.5], 4), [1 .5 .25 .125]); near(stepz(1, [1 -.5], 3), [1 1.5 1.75]);
t = (0:999)' / 1000; s1 = sin(2 * pi * 20 * t); s2 = sin(2 * pi * 200 * t); m = 100:900; d = @(u, v) max(abs(u(m) - v(m)));
assert(d(lowpass(s1 + s2, 60, 1000), s1) < 0.002 && d(highpass(s1 + s2, 60, 1000), s2) < 0.002 && d(bandpass(s1 + s2, [150 250], 1000), s2) < 0.002 && d(bandstop(s1 + s2, [150 250], 1000), s1) < 0.01);
near(sgolayfilt((1:9) .^ 2, 2, 5), (1:9) .^ 2); near(medfilt1([1 9 2 3], 3), [1 2 3 2]);

% spectra and transforms
[p, f] = periodogram(s1, [], 1000, 1000); near([p(21) f(21) sum(p)], [0.5 20 0.5]);
near(pwelch(x, 8, 4, 8, 10), [0.0101876582127 0.0329655298384 0.102594865634 0.1164172202 0.05306070972]);
z = cpsd(x, flipud(x), 8, 4, 8, 10); near([real(z) imag(z)], [-0.00518168449156 0.00220457174335 0.00353699533695 0.00789441323043 0.00616767288267 0 0.00669540207069 -0.0396996188077 -0.0273825146748 0]);
[p, f] = pwelch(s1 + s2, hann(200), 100, 200, 1000); assert(f(end) == 500 && p(41) > 1e3 * p(61)); near(bandpower(s1), 0.5);
[c, f] = mscohere(s1 + t, 2 * s1 + 2 * t, 100, 50, 128, 1000); near(c, ones(65, 1));
[s, f, u] = spectrogram(s1, 100, 50, 128, 1000); assert(isequal(size(s), [65 19]) && abs(u(1) - 0.05) < 1e-12);
near(imag(hilbert(cos(2 * pi * (0:7) / 8))), sin(2 * pi * (0:7) / 8)); near(envelope(s2 .* (2 + s1)), 2 + s1);
near(idct(dct(x)), x); near(dct([1 2 3]), [6 / sqrt(3), -sqrt(2), 0]); near(czt(x), fft(x)); near(goertzel(x, [2 5]), subsref(fft(x), substruct('()', {[2 5]})));
[r, l] = xcorr([1 2 3], [1 1]); near(r, [0 1 3 5 3]); assert(isequal(l, -2:2)); near(xcorr([1 2 3], 1, 'coeff'), [8 14 8] / 14); near(xcov([1 2 3], 1), [0 2 0]);
u = repmat(x, 30, 1); r = xcorr(u, 3); near(r(4:7), arrayfun(@(k) u(1:end-k)' * u(k+1:end), 0:3)); assert(finddelay([1 2 3 0 0], [0 0 1 2 3]) == 2);

% rates
near(resample(x(1:8), 3, 2), [0.34580949358 0.601558322542 0.970477090749 0.330600279742 -1.11269724425 -0.855541106733 0.905948829536 1.105473449 -0.254562822907 -0.537325515198 0.339889435968 0.522840461649]); near(resample(x, 1, 4), [0.22500961126 0.0879785753146 0.277307971042 -0.0610341090677 -0.177586506316]);
assert(isequal(upsample([1 2], 3), [1 0 0 2 0 0]) && isequal(downsample(1:7, 3, 1), [2 5]) && isequal(buffer(1:5, 3, 1), [0 2 4; 1 3 5; 2 4 0]) && isequal(buffer(1:4, 3), [1 4; 2 0; 3 0]));
u = sin(2 * pi * (0:399) / 100); assert(max(abs(decimate(u, 4) - u(1:4:end))) < 0.02 && max(abs(interp(u(1:4:end), 4) - u)) < 0.01 && numel(resample(u, 160, 147)) == ceil(400 * 160 / 147));

% waveforms and measures
near(chirp([0 1], 0, 1, 1), [1 -1]); assert(isequal(rectpuls([-.5 0 .5]), [1 1 0]) && isequal(tripuls([-.5 -.25 0]), [0 .5 1]) && isequal(pulstran(0:3, [0; 2], @rectpuls), [1 0 1 0]));
near(gauspuls(0, 10), 1); near([rms([3 4]), peak2peak([1 5 2]), peak2rms([1 -1]), rssq([3 4])], [sqrt(12.5) 4 1 5]);
near([mag2db(10) db2mag(20) pow2db(10) db2pow(20) db(100)], [20 10 10 100 40]);
near(thd(s2 + 0.1 * sin(2 * pi * 400 * t), 1000), -20, 1e-3); near(snr([3 4], [.3 .4]), 20);
[p, l, w, r] = findpeaks([0 2 1 5 0 3 3 0]); assert(isequal(p, [2 5 3]) && isequal(l, [2 4 6]) && isequal(r, [1 5 3])); near(w(2), 1.125);
[p, l] = findpeaks([0 2 1 5 0 3 0], 'MinPeakHeight', 2.5, 'SortStr', 'ascend'); assert(isequal(p, [3 5])); [~, l] = findpeaks([0 2 1 5 0 3 0], 'MinPeakDistance', 3); assert(isequal(l, 4));
[~, l] = findpeaks([0 2 1 5 0 3 0], 10, 'MinPeakProminence', 2); near(l, [.3 .5]); [~, l] = findpeaks([0 2 1 5 0 3 0], 'NPeaks', 1); assert(l == 2);
assert(isequal(complex(3 + 4i), 3 + 4i) && fails(@() butter(2, 1.5)) && fails(@() filtfilt(1, [1 2 3], 1:4)) && fails(@() firpm(2, [0 1], [1 1])));
freqz(b, a); zplane(b, a); spectrogram(s1); pwelch(s1); periodogram(s1); findpeaks(s1); stepz(b, a); close all

function near(a, b, tol)
    if nargin < 3, tol = 1e-8; end
    a = a(:); b = b(:);
    if numel(a) ~= numel(b) || ~all(abs(a - b) <= tol * max(1, max(abs(b)))), disp(a.'), disp(b.'), error('Values differ.'); end
end
function t = fails(f)
    t = false;
    try, f(); catch, t = true; end
end
