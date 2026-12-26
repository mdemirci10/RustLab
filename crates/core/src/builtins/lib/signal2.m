% Signals, second part: filter design from specifications, short-time spectra, wavelets and change points.

% --- designfilt ---
function d = designfilt(kind, varargin)
    if nargin < 1, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    t = regexp(lower(char(kind)), '^(lowpass|highpass|bandpass|bandstop|differentiator|hilbert|arbmag)(fir|iir)$', 'tokens', 'once');
    if isempty(t), error('signal:designfilt:response', 'Unknown response type ''%s''. Use for example ''lowpassfir'' or ''bandpassiir''.', char(kind)); end
    if mod(numel(varargin), 2), error('signal:designfilt:pairs', 'Specifications must be given as pairs of names and values.'); end
    names = {'FilterOrder', 'NumeratorOrder', 'DenominatorOrder', 'CutoffFrequency', 'CutoffFrequency1', 'CutoffFrequency2', 'HalfPowerFrequency', 'HalfPowerFrequency1', 'HalfPowerFrequency2', 'PassbandFrequency', 'PassbandFrequency1', 'PassbandFrequency2', 'StopbandFrequency', 'StopbandFrequency1', 'StopbandFrequency2', ...
        'PassbandRipple', 'PassbandRipple1', 'PassbandRipple2', 'StopbandAttenuation', 'StopbandAttenuation1', 'StopbandAttenuation2', 'TransitionWidth', 'Frequencies', 'Amplitudes', 'DesignMethod', 'SampleRate', 'Window', 'PassbandWeight', 'StopbandWeight', 'StopbandWeight1', 'StopbandWeight2', 'PassbandWeight1', 'PassbandWeight2', 'MatchExactly', 'ScalePassband', 'MinOrder'};
    s = struct(); for k = 1:2:numel(varargin), i = find(strcmpi(char(varargin{k}), names)); if isempty(i), error('signal:designfilt:name', 'Unknown specification ''%s''.', char(varargin{k})); end, s.(names{i}) = varargin{k+1}; end
    fs = 2; if isfield(s, 'SampleRate'), fs = s.SampleRate; end
    method = ''; if isfield(s, 'DesignMethod'), method = lower(char(s.DesignMethod)); end
    f = fieldnames(s); for k = 1:numel(f), if contains(f{k}, 'Frequenc') && ~strcmp(f{k}, 'Frequencies') && ~(isscalar(s.(f{k})) && s.(f{k}) > 0 && s.(f{k}) < fs / 2), error('signal:designfilt:frequency', '%s must lie between 0 and half of the sample rate.', f{k}); end, end
    [type, imp] = t{:}; band = any(strcmp(type, {'bandpass', 'bandstop'}));
    e = @(n) dfband_(s, n, band, 2 / fs); p = e('PassbandFrequency'); q = e('StopbandFrequency'); N = []; if isfield(s, 'FilterOrder'), N = s.FilterOrder; if ~isscalar(N) || N < 1 || N ~= round(N), error('signal:designfilt:order', 'The filter order must be a positive whole number.'); end, end
    g = @(n, d) dfvalue_(s, n, d); bad = @() error('signal:designfilt:set', 'These specifications do not determine a %s%s filter. Give for example the order and a cutoff frequency, or passband and stopband frequencies.', type, imp);
    if strcmp(imp, 'iir')
        if ~any(strcmp(type, {'lowpass', 'highpass', 'bandpass', 'bandstop'})), error('signal:designfilt:response', 'Unknown response type ''%s''.', char(kind)); end
        w = struct('lowpass', 'low', 'highpass', 'high', 'bandpass', 'bandpass', 'bandstop', 'stop').(type); rp = g('PassbandRipple', 1); rs = g('StopbandAttenuation', 60); h = e('HalfPowerFrequency');
        if ~isempty(N)
            if band, if mod(N, 2), error('signal:designfilt:order', 'The order of band filters must be even.'); end, N = N / 2; end
            if ~isempty(h), method = dfmethod_(method, 'butter'); [z, r, k] = butter(N, h, w);
            elseif ~isempty(p) && isfield(s, 'StopbandAttenuation'), method = dfmethod_(method, 'ellip'); [z, r, k] = ellip(N, rp, rs, p, w);
            elseif ~isempty(p), method = dfmethod_(method, 'cheby1'); [z, r, k] = cheby1(N, rp, p, w);
            elseif ~isempty(q), method = dfmethod_(method, 'cheby2'); [z, r, k] = cheby2(N, rs, q, w);
            else, bad(); end
        else
            if isempty(p) || isempty(q), bad(); end
            rs = max([rs, g('StopbandAttenuation1', -Inf), g('StopbandAttenuation2', -Inf)]); if ~isfield(s, 'StopbandAttenuation') && (isfield(s, 'StopbandAttenuation1') || isfield(s, 'StopbandAttenuation2')), rs = max(g('StopbandAttenuation1', -Inf), g('StopbandAttenuation2', -Inf)); end
            rp = min([rp, g('PassbandRipple1', Inf), g('PassbandRipple2', Inf)]); method = dfmethod_(method, 'butter', 'cheby1', 'cheby2', 'ellip');
            switch method
                case 'butter', [n, wn] = buttord(p, q, rp, rs); [z, r, k] = butter(n, wn, w);
                case 'cheby1', [n, wn] = cheb1ord(p, q, rp, rs); [z, r, k] = cheby1(n, rp, wn, w);
                case 'cheby2', [n, wn] = cheb2ord(p, q, rp, rs); [z, r, k] = cheby2(n, rs, wn, w);
                otherwise, [n, wn] = ellipord(p, q, rp, rs); [z, r, k] = ellip(n, rp, rs, wn, w);
            end
        end
        c = zp2sos(z, r, k); d = digitalFilter(c, type, imp, method, fs, s); return
    end
    c = e('CutoffFrequency');
    switch type
        case {'differentiator', 'hilbert', 'arbmag'}
            if isempty(N), bad(); end
            if strcmp(type, 'arbmag')
                if ~isfield(s, 'Frequencies') || ~isfield(s, 'Amplitudes'), bad(); end
                F = s.Frequencies(:).' * 2 / fs; A = s.Amplitudes(:).'; method = dfmethod_(method, 'freqsamp', 'equiripple', 'ls'); m = 512; x = interp1(F, A, (0:m) / m, 'linear', 0);
                X = x .* exp(-1i * pi * N / 2 * (0:m) / m); y = real(ifft([X(1:m), real(X(m+1)), conj(X(m:-1:2))])); b = y(1:N+1) .* hamming(N + 1).';
            else
                % Least squares with sines: antisymmetric coefficients
                tw = g('TransitionWidth', 0.1 * fs) * 2 / fs; method = dfmethod_(method, 'ls', 'equiripple'); w = linspace(tw / 2, 1 - tw / 2, 16 * N).' * pi; if strcmp(type, 'differentiator'), if mod(N, 2), w = linspace(0.001, 1, 16 * N).' * pi; end, v = w; else, v = ones(size(w)); end
                x = (0:N) - N / 2; h = x(x > 0); u = (2 * sin(w * h)) \ v; b = zeros(1, N + 1); b(x > 0) = -u; b(x < 0) = flipud(u); if strcmp(type, 'hilbert'), b = -b; end
            end
        otherwise
            on = strcmp(type, 'lowpass') || strcmp(type, 'bandstop');
            if ~isempty(N) && ~isempty(c)
                method = dfmethod_(method, 'window'); if mod(N, 2) && any(strcmp(type, {'highpass', 'bandstop'})), error('signal:designfilt:order', 'This response needs an even order.'); end, v = {}; if isfield(s, 'Window'), v = {dfwindow_(s.Window, N + 1)}; end, w = struct('lowpass', 'low', 'highpass', 'high', 'bandpass', 'bandpass', 'bandstop', 'stop').(type); b = fir1(N, c, w, v{:});
            elseif ~isempty(p) && ~isempty(q)
                F = sort([p q]); a = double(xor(mod(floor((0:2*numel(p)+1) / 2), 2) == 1, on)); F = [0 F 1]; rp = min([g('PassbandRipple', 1), g('PassbandRipple1', Inf), g('PassbandRipple2', Inf)]); r = [g('StopbandAttenuation', 60), 0]; dp = (10 ^ (rp / 20) - 1) / (10 ^ (rp / 20) + 1); m = a(1:2:end);
                if band && ~on, ds = 10 .^ (-[g('StopbandAttenuation1', r(1)), g('StopbandAttenuation2', r(1))] / 20); dv = [ds(1), dp, ds(2)]; elseif band, dv = [dp, 10 ^ (-r(1) / 20), dp]; elseif on, dv = [dp, 10 ^ (-r(1) / 20)]; else, dv = [10 ^ (-r(1) / 20), dp]; end
                if ~isempty(N)
                    method = dfmethod_(method, 'equiripple', 'ls'); w = ones(1, numel(m)); if strcmp(method, 'ls'), b = firls(N, F, a, w); else, b = firpm(N, F, a, w); end
                elseif strcmp(method, 'kaiserwin')
                    [n, wn, beta, k] = kaiserord(F(2:end-1), m, dv); for n = n:n + 200, if any(strcmp(k, {'high', 'stop'})) && mod(n, 2), continue, end, b = fir1(n, wn, k, kaiser(n + 1, beta), 'noscale'); if dfmeets_(b, F, m, dv), break, end, end
                else
                    method = dfmethod_(method, 'equiripple'); x = min(F(3:2:end) - F(2:2:end-1)); n = max(3, ceil((-20 * log10(sqrt(min(dv(m == 1)) * min(dv(m == 0)))) - 13) / (14.6 * x / 2)) - 4); ok = false;
                    for n = n:n + 300, if m(end) == 1 && mod(n, 2), continue, end, b = firpm(n, F, a, max(dv) ./ dv); if dfmeets_(b, F, m, dv), ok = true; break, end, end
                    if ~ok, error('signal:designfilt:converge', 'No equiripple filter meets these specifications; try the design method ''kaiserwin''.'); end
                end
            else, bad(); end
    end
    d = digitalFilter(b(:).', type, imp, method, fs, s);
end
function v = dfband_(s, n, band, k)
    v = []; if band, if isfield(s, [n '1']) && isfield(s, [n '2']), v = [s.([n '1']), s.([n '2'])] * k; if v(1) >= v(2), error('signal:designfilt:frequency', '%s1 must be less than %s2.', n, n); end, end, elseif isfield(s, n), v = s.(n) * k; end
end
function v = dfvalue_(s, n, d), v = d; if isfield(s, n), v = s.(n); if ~isscalar(v) || ~(v > 0), error('signal:designfilt:value', '%s must be a positive number.', n); end, end, end
function m = dfmethod_(m, varargin), if isempty(m), m = varargin{1}; elseif ~any(strcmp(m, varargin)), error('signal:designfilt:method', 'The design method ''%s'' does not fit these specifications; use %s.', m, strjoin(varargin, ' or ')); end, end
function w = dfwindow_(w, n), a = {}; if iscell(w), a = w(2:end); w = w{1}; end, if ~isnumeric(w), w = feval(w, n, a{:}); end, end
function ok = dfmeets_(b, F, m, dv)
    ok = true; for k = 1:numel(m), w = linspace(F(2*k-1), F(2*k), max(64, 8 * numel(b))) * pi; h = abs(polyval(fliplr(b), exp(-1i * w))); if any(abs(h - m(k)) > dv(k) * 1.001 + 1e-9), ok = false; return, end, end
end

% --- short-time spectra ---
function [o, fs] = stftargs_(args)
    fs = []; if ~isempty(args) && isnumeric(args{1}), fs = args{1}; args(1) = []; elseif ~isempty(args) && isa(args{1}, 'duration'), fs = 1 / seconds(args{1}); args(1) = []; end
    o = testopts_(struct('window', [], 'overlaplength', [], 'fftlength', [], 'frequencyrange', 'centered', 'method', 'wola', 'conjugatesymmetric', false, 'outputtimedimension', 'acrosscolumns', 'inputtimedimension', 'acrosscolumns'), args);
    if isempty(o.window), o.window = hann(128, 'periodic'); end, o.window = double(o.window(:)); m = numel(o.window);
    if isempty(o.overlaplength), o.overlaplength = floor(0.75 * m); end, if isempty(o.fftlength), o.fftlength = max(128, m); end
    if o.overlaplength >= m || o.overlaplength < 0, error('signal:stft:overlap', 'The overlap must be less than the length of the window.'); end
    if o.fftlength < m, error('signal:stft:fftlength', 'The FFT length must not be less than the length of the window.'); end
    if ~any(strcmpi(o.frequencyrange, {'centered', 'twosided', 'onesided'})), error('signal:stft:range', 'The frequency range must be ''centered'', ''twosided'' or ''onesided''.'); end
end
function varargout = stft(x, varargin)
    [o, fs] = stftargs_(varargin); x = sigcol_(x); w = o.window; m = numel(w); h = m - o.overlaplength; n = o.fftlength; N = size(x, 1);
    if N < m, error('signal:stft:short', 'The signal must have at least as many samples as the window.'); end
    K = floor((N - o.overlaplength) / h); i = (1:m).' + (0:K-1) * h; S = zeros(n, K, size(x, 2)); for c = 1:size(x, 2), v = x(:, c); S(:, :, c) = fft(reshape(v(i), m, K) .* w, n); end
    f = (0:n-1).' / n;
    switch lower(o.frequencyrange)
        case 'centered', k = floor((n - 1) / 2); S = circshift(S, k, 1); f = ((0:n-1).' - k) / n;
        case 'onesided', if ~isreal(x), error('signal:stft:onesided', 'One-sided spectra need a real signal.'); end, k = floor(n / 2) + 1; S = S(1:k, :, :); f = f(1:k);
    end
    t = ((0:K-1).' * h + m / 2); if isempty(fs), f = f * 2 * pi; else, f = f * fs; t = t / fs; end
    if nargout == 0, imagesc(t, f, 20 * log10(abs(S(:, :, 1)) + 1e-12)); axis xy; colorbar; xlabel('Time'); ylabel('Frequency'); title('Short-Time Fourier Transform'); return, end
    varargout = {S, f, t};
end
function [x, t] = istft(S, varargin)
    [o, fs] = stftargs_(varargin); w = o.window; m = numel(w); h = m - o.overlaplength; n = o.fftlength; K = size(S, 2);
    switch lower(o.frequencyrange)
        case 'centered', S = circshift(S, -floor((n - 1) / 2), 1);
        case 'onesided', if size(S, 1) ~= floor(n / 2) + 1, error('signal:istft:size', 'The number of rows must fit the FFT length.'); end, S = [S; conj(S(ceil(n / 2):-1:2, :, :))];
    end
    if size(S, 1) ~= n, error('signal:istft:size', 'The number of rows must equal the FFT length.'); end
    y = ifft(S); if o.conjugatesymmetric || strcmpi(o.frequencyrange, 'onesided'), y = real(y); end, y = y(1:m, :, :); p = 1; if strcmpi(o.method, 'ola'), p = 0; end
    N = m + (K - 1) * h; x = zeros(N, size(S, 3)); i = (1:m).' + (0:K-1) * h; g = accumarray(i(:), repmat(w .^ (p + 1), K, 1), [N 1]); g(g < 1e-10 * max(g)) = 1;
    for c = 1:size(S, 3), v = y(:, :, c) .* w .^ p; v = v(:); if isreal(v), q = accumarray(i(:), v, [N 1]); else, q = complex(accumarray(i(:), real(v), [N 1]), accumarray(i(:), imag(v), [N 1])); end, x(:, c) = q ./ g; end
    if isreal(x) == false && max(abs(imag(x(:)))) < 1e-10 * max(abs(x(:))), x = real(x); end
    t = (0:N-1).'; if ~isempty(fs), t = t / fs; end
end
function varargout = pspectrum(x, varargin)
    % Power spectrum with a Kaiser window: a sine of amplitude A shows a peak of A^2/2
    fs = []; if ~isempty(varargin) && isnumeric(varargin{1}), if isscalar(varargin{1}), fs = varargin{1}; else, fs = 1 / mean(diff(varargin{1})); end, varargin(1) = []; end
    [varargin, kind] = sigflag_(varargin, 'power', 'spectrogram', 'persistence'); if isempty(kind), kind = 'power'; end
    if strcmp(kind, 'persistence'), error('signal:pspectrum:type', 'Persistence spectra are not supported; use ''power'' or ''spectrogram''.'); end
    o = testopts_(struct('frequencylimits', [], 'frequencyresolution', [], 'leakage', 0.5, 'timeresolution', [], 'overlappercent', [], 'twosided', [], 'minthreshold', -Inf, 'reassign', false), varargin);
    if o.reassign, error('signal:pspectrum:reassign', 'Reassignment is not supported.'); end
    if ~isscalar(o.leakage) || o.leakage < 0 || o.leakage > 1, error('signal:pspectrum:leakage', 'The leakage must be between 0 and 1.'); end
    x = sigcol_(x); norm_ = isempty(fs); if norm_, fs = 2 * pi; end, N = size(x, 1); two = ~isreal(x); if ~isempty(o.twosided), two = o.twosided; end
    lim = o.frequencylimits; if isempty(lim), lim = [-fs / 2 * two, fs / 2]; end, if numel(lim) ~= 2 || lim(1) >= lim(2), error('signal:pspectrum:limits', 'The frequency limits must be two increasing numbers.'); end
    beta = 40 * (1 - o.leakage); u = kaiser(1000, beta); enbw = 1000 * sum(u .^ 2) / sum(u) ^ 2; spec = strcmp(kind, 'spectrogram');
    if ~isempty(o.timeresolution), m = round(o.timeresolution * fs / (1 + (norm_) * (2 * pi - 1))); elseif ~isempty(o.frequencyresolution), m = ceil(enbw * fs / o.frequencyresolution); elseif spec, m = max(min(N, 16), ceil(N / 8)); else, m = N; end
    if m > N, if ~isempty(o.frequencyresolution), error('signal:pspectrum:resolution', 'The signal is too short for this frequency resolution; the finest is %g.', enbw * fs / N); end, m = N; end
    w = kaiser(m, beta); v = 0.5; if ~isempty(o.overlappercent), v = o.overlappercent / 100; elseif spec, v = 1 - 1 / (2 * enbw - 1); end, h = max(1, m - floor(v * m)); K = floor((N - m) / h) + 1; F = 4096; if spec, F = 1024; end
    f = linspace(lim(1), lim(2), F).'; P = zeros(F, K, size(x, 2)); a = exp(1i * 2 * pi * lim(1) / fs); r = exp(-1i * 2 * pi * (lim(2) - lim(1)) / (F - 1) / fs);
    for c = 1:size(x, 2), for k = 1:K, s = x((k-1)*h+(1:m), c) .* w; P(:, k, c) = abs(czt(s, F, r, a)) .^ 2 / sum(w) ^ 2; end, end
    if ~two, q = f > 0.5 * enbw * fs / m & f < fs / 2 - 0.5 * enbw * fs / m; P = P .* (1 + q); end
    t = ((0:K-1).' * h + (m - 1) / 2); if ~norm_, t = t / fs; end
    if ~spec, P = reshape(mean(P, 2), F, []); end, if isfinite(o.minthreshold), P(10 * log10(P) < o.minthreshold) = 0; end
    if nargout == 0
        l = 'Frequency (Hz)'; if norm_, l = 'Frequency (rad/sample)'; end
        if spec, imagesc(t, f, 10 * log10(P(:, :, 1) + realmin)); axis xy; colorbar; xlabel('Time (s)'); ylabel(l); else, plot(f, 10 * log10(P)); grid on; xlabel(l); ylabel('Power Spectrum (dB)'); end, title('pspectrum'); return
    end
    varargout = {P, f, t};
end

% --- wavelets ---
function varargout = wfilters(name, kind)
    % Analysis low and high, synthesis low and high
    [ld, lr] = wscaling_(name); hr = wqmf_(fliplr(ld)); hd = fliplr(wqmf_(lr)); r = {ld, hd, lr, hr};
    if nargin > 1, i = struct('d', [1 2], 'r', [3 4], 'l', [1 3], 'h', [2 4]); k = lower(char(kind)); if ~isfield(i, k), error('Wavelet:wfilters', 'The type must be ''d'', ''r'', ''l'' or ''h''.'); end, r = r(i.(k)); end
    varargout = r(1:max(nargout, 1));
end
function y = wqmf_(x), y = fliplr(x); y(2:2:end) = -y(2:2:end); end
function [ld, lr] = wscaling_(name)
    if ~ischar(name) && ~(isstring(name) && isscalar(name)), error('Wavelet:name', 'The wavelet must be given by its name, such as ''db4''.'); end
    name = lower(char(name)); if strcmp(name, 'haar'), name = 'db1'; end, t = regexp(name, '^(db|sym|coif|bior|rbio)([\d.]+)$', 'tokens', 'once');
    if isempty(t), error('Wavelet:name', 'Unknown wavelet ''%s''. Available are haar, dbN, symN, coif1 and biorN.M.', name); end
    n = str2double(t{2});
    switch t{1}
        case {'db', 'sym'}
            if n < 1 || n ~= round(n) || n > 20 || (strcmp(t{1}, 'sym') && n > 12), error('Wavelet:name', 'Wavelets db1 to db20 and sym1 to sym12 are available.'); end
            % Spectral factor of (1 - y)^N P(y), y = (2 - z - 1/z) / 4
            c = zeros(1, n); for k = 0:n - 1, c(n - k) = nchoosek(n - 1 + k, k); end, y = roots(c); for k = 1:3, y = y - polyval(c, y) ./ polyval(polyder(c), y); end
            z = zeros(0, 1); for k = 1:numel(y), b = 1 - 2 * y(k); q = b + sqrt(b ^ 2 - 1) * [1; -1]; [~, j] = min(abs(q)); z(k, 1) = q(j); end
            if strcmp(t{1}, 'sym') && n > 3, z = wsym_(z, n); end
            z = [z; -ones(n, 1)]; lr = 1; z = z(wleja_(z)); for k = 1:numel(z), lr = conv(lr, [1, -z(k)]); end, lr = real(lr); lr = lr / sum(lr) * sqrt(2); if n == 1, lr = [1 1] / sqrt(2); end
            if strcmp(t{1}, 'sym') && n > 3, m = (0:2*n-1) * (lr .^ 2).'; if m < n - 0.5, lr = fliplr(lr); end, end, ld = fliplr(lr);
        case 'coif'
            if n ~= 1, error('Wavelet:name', 'Of the coiflets only coif1 is available.'); end, s = sqrt(7); ld = [s - 3, 1 - s, 14 - 2 * s, 14 + 2 * s, 5 + s, 1 - s] / (16 * sqrt(2)); lr = fliplr(ld);
        otherwise
            v = sscanf(t{2}, '%d.%d'); if numel(v) < 2 || v(1) < 1 || v(1) > 3 || mod(sum(v), 2) || v(2) > 9 || v(2) < 1, error('Wavelet:name', 'Of the biorthogonal wavelets N.M with N = 1, 2, 3 and N + M even is available.'); end
            % Splines (Cohen, Daubechies and Feauveau)
            r = v(1); d = v(2); K = (r + d) / 2; a = 1; for k = 1:r, a = conv(a, [1 1] / 2); end, b = 1; for k = 1:d, b = conv(b, [1 1] / 2); end
            P = zeros(1, 2 * K - 1); q = 1; for k = 0:K - 1, c = nchoosek(K - 1 + k, k) * q; m = (2 * (K - 1) + 1 - numel(c)) / 2; P = P + [zeros(1, m), c, zeros(1, m)]; q = conv(q, [-1 2 -1] / 4); end, b = conv(b, P);
            z = zeros(1, (numel(b) - numel(a)) / 2); ld = b; lr = [z, a, z]; if mod(numel(b), 2), ld = [0, b]; lr = [lr, 0]; end, ld = ld * sqrt(2); lr = lr * sqrt(2); if t{1}(1) == 'r', x = ld; ld = fliplr(lr); lr = fliplr(x); end
    end
end
function i = wleja_(z)
    % An order of the roots that keeps the products accurate
    n = numel(z); [~, k] = max(abs(z)); i = k; left = setdiff(1:n, k); d = zeros(1, n);
    while ~isempty(left), s = arrayfun(@(j) sum(log(abs(z(j) - z(i)) + 1e-30)), left); [~, k] = max(s); i(end+1) = left(k); left(k) = []; end
end
function best = wsym_(z, n)
    % Of all choices between z and 1/z, the one with the most linear phase
    k = find(imag(z) > 1e-9); r = find(abs(imag(z)) <= 1e-9); g = [num2cell(r(:).'), arrayfun(@(i) [i, wconj_(z, i)], k(:).', 'UniformOutput', false)]; m = numel(g); w = linspace(0.02, 0.9, 60) * pi; e = exp(1i * w); low = Inf;
    for c = 0:2 ^ (m - 1) - 1
        q = z; for j = 1:m, if bitand(floor(c / 2 ^ (j - 1)), 1), q(g{j}) = 1 ./ q(g{j}); end, end
        f = ones(size(e)); for j = 1:numel(q), f = f .* (1 - q(j) ./ e); end, p = unwrap(angle(f)); p = p - pi * round(p(1) / pi); s = (p * w.') / (w * w.'); v = norm(p - s * w); if v < low - 1e-9, low = v; best = q; end
    end
end
function j = wconj_(z, i), [~, j] = min(abs(z - conj(z(i)))); end
function [ld, hd, lr, hr, mode, rest] = wargs_(args, back)
    % Name or filters, then 'mode', extension
    mode = 'sym'; rest = {}; if isempty(args), error('MATLAB:minrhs', 'Not enough input arguments.'); end
    if isnumeric(args{1}), if numel(args) < 2 || ~isnumeric(args{2}), error('Wavelet:filters', 'Give a wavelet name or two filters.'); end, if back, lr = args{1}(:).'; hr = args{2}(:).'; ld = fliplr(lr); hd = fliplr(hr); else, ld = args{1}(:).'; hd = args{2}(:).'; lr = fliplr(ld); hr = fliplr(hd); end, args(1:2) = [];
    else, [ld, hd, lr, hr] = wfilters(args{1}); args(1) = []; end
    k = 1; while k <= numel(args), if (ischar(args{k}) || isstring(args{k})) && strcmpi(args{k}, 'mode') && k < numel(args), mode = lower(char(args{k+1})); k = k + 2; else, rest{end+1} = args{k}; k = k + 1; end, end
    if ~any(strcmp(mode, {'sym', 'symh', 'zpd', 'per', 'ppd', 'symw', 'sp0', 'spd', 'sp1'})), error('Wavelet:mode', 'Unknown extension mode ''%s''.', mode); end
end
function y = wextend_(x, n, mode)
    N = numel(x); i = 1-n:N+n;
    switch mode
        case {'sym', 'symh'}, j = mod(i - 1, 2 * N) + 1; j(j > N) = 2 * N + 1 - j(j > N); y = x(j);
        case 'symw', if N == 1, y = x(ones(size(i))); return, end, j = mod(i - 1, 2 * N - 2) + 1; j(j > N) = 2 * N - j(j > N); y = x(j);
        case 'zpd', y = [zeros(1, n), x, zeros(1, n)];
        case 'sp0', y = x(min(max(i, 1), N));
        case {'spd', 'sp1'}, a = x(min(2, N)) - x(1); b = x(N) - x(max(N - 1, 1)); y = [x(1) + a * (-n:-1), x, x(N) + b * (1:n)];
        otherwise, if strcmp(mode, 'per') && mod(N, 2), x = [x, x(N)]; N = N + 1; i = 1-n:N+n; end, y = x(mod(i - 1, N) + 1);
    end
end
function [a, d] = dwt(x, varargin)
    if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    if ~isnumeric(x) || ~isvector(x) || isempty(x), error('Wavelet:signal', 'The signal must be a nonempty vector.'); end
    [ld, hd, ~, ~, mode] = wargs_(varargin, false); c = iscolumn(x) && numel(x) > 1; [a, d] = dwt_(double(x(:).'), ld, hd, mode); if c, a = a.'; d = d.'; end
end
function [a, d] = dwt_(x, ld, hd, mode)
    n = numel(ld);
    if strcmp(mode, 'per'), y = wextend_(x, n / 2, mode); k = 2 * ceil(numel(x) / 2); a = conv(y, ld, 'valid'); d = conv(y, hd, 'valid'); a = a(2:2:k); d = d(2:2:k);
    else, y = wextend_(x, n - 1, mode); a = conv(y, ld, 'valid'); d = conv(y, hd, 'valid'); a = a(2:2:end); d = d(2:2:end); end
end
function x = idwt(a, d, varargin)
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    [~, ~, lr, hr, mode, rest] = wargs_(varargin, true); L = []; if ~isempty(rest), L = rest{1}; end, c = iscolumn(a) && iscolumn(d) && max(numel(a), numel(d)) > 1; if isempty(a), a = zeros(size(d)); end, if isempty(d), d = zeros(size(a)); end
    if numel(a) ~= numel(d), error('Wavelet:idwt', 'The approximation and the details must have the same length.'); end
    x = idwt_(a(:).', d(:).', lr, hr, mode, L); if c, x = x.'; end
end
function x = idwt_(a, d, lr, hr, mode, L)
    n = numel(lr); m = numel(a);
    if strcmp(mode, 'per')
        if isempty(L), L = 2 * m; end, u = zeros(1, 2 * m); v = u; u(1:2:end) = a; v(1:2:end) = d; q = 2 * m; e = mod((0:n+q-2), q) + 1; f = conv(u, lr) + conv(v, hr); x = accumarray(e(:), f(:), [q 1]).'; x = circshift(x, 1 - n / 2); x = x(1:L);
    else
        if isempty(L), L = 2 * m - n + 2; end, u = zeros(1, 2 * m - 1); v = u; u(1:2:end) = a; v(1:2:end) = d; f = conv(u, lr) + conv(v, hr); s = floor((numel(f) - L) / 2); if s < 0, error('Wavelet:idwt', 'The length is too large.'); end, x = f(s+1:s+L);
    end
end
function [C, L] = wavedec(x, n, varargin)
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    [ld, hd, ~, ~, mode] = wargs_(varargin, false); if ~isscalar(n) || n < 1 || n ~= round(n), error('Wavelet:level', 'The level must be a positive whole number.'); end
    col = iscolumn(x); a = double(x(:).'); C = []; L = numel(a); for k = 1:n, [a, d] = dwt_(a, ld, hd, mode); C = [d, C]; L = [numel(d), L]; end, C = [a, C]; L = [numel(a), L]; if col, C = C.'; L = L.'; end
end
function x = waverec(C, L, varargin), x = appcoef(C, L, varargin{:}, 0); end
function a = appcoef(C, L, varargin)
    [~, ~, lr, hr, mode, rest] = wargs_(varargin, true); n = numel(L) - 2; k = n; if ~isempty(rest), k = rest{1}; end, if k < 0 || k > n, error('Wavelet:level', 'The level must lie between 0 and %d.', n); end
    if sum(L(1:end-1)) ~= numel(C), error('Wavelet:lengths', 'The coefficients do not fit the lengths in L.'); end
    a = C(1:L(1)); c = iscolumn(C); a = a(:).'; for j = n:-1:k+1, d = detcoef(C, L, j); a = idwt_(a, d(:).', lr, hr, mode, L(end - j + 1)); end, if c, a = a.'; end
end
function varargout = detcoef(C, L, k, varargin)
    n = numel(L) - 2; if nargin < 3, k = n; end, if (ischar(k) || isstring(k)) || iscell(k), k = 1:n; end, if any(k < 1 | k > n), error('Wavelet:level', 'The level must lie between 1 and %d.', n); end
    e = cumsum(L(:)); r = {}; for j = k(:).', i = n - j + 1; r{end+1} = C(e(i)+1:e(i+1)); end, if numel(r) > 1 && nargout <= 1, varargout = {r}; else, varargout = r; end
end
function x = wrcoef(kind, C, L, varargin)
    % One part of the signal, rebuilt from the coefficients of one level
    [~, ~, ~, ~, ~, rest] = wargs_(varargin, true); n = numel(L) - 2; k = n; if ~isempty(rest), k = rest{1}; varargin(cellfun(@(v) isnumeric(v) && isscalar(v), varargin)) = []; end, e = [0; cumsum(L(:))]; D = zeros(size(C));
    if strcmpi(kind, 'd'), i = e(n-k+2)+1:e(n-k+3); D(i) = C(i); x = waverec(D, L, varargin{:}); return, end, i = 1:e(2); D(i) = C(i); for j = k+1:n, i = e(n-j+2)+1:e(n-j+3); D(i) = C(i); end, x = waverec(D, L, varargin{:});
end
function [A, H, V, D] = dwt2(X, varargin)
    [ld, hd, ~, ~, mode] = wargs_(varargin, false); X = double(X); lo = []; hi = []; for i = 1:size(X, 1), [lo(i, :), hi(i, :)] = dwt_(X(i, :), ld, hd, mode); end
    A = []; H = []; V = []; D = []; for j = 1:size(lo, 2), [a, d] = dwt_(lo(:, j).', ld, hd, mode); A(:, j) = a.'; H(:, j) = d.'; [a, d] = dwt_(hi(:, j).', ld, hd, mode); V(:, j) = a.'; D(:, j) = d.'; end
end
function X = idwt2(A, H, V, D, varargin)
    [~, ~, lr, hr, mode, rest] = wargs_(varargin, true); s = {[], []}; if ~isempty(rest), s = num2cell(rest{1}(1:2)); end, lo = []; hi = []; z = size([A; H; V; D]); q = zeros(size(A)); if isempty(H), H = q; end, if isempty(V), V = q; end, if isempty(D), D = q; end
    for j = 1:size(A, 2), lo(:, j) = idwt_(A(:, j).', H(:, j).', lr, hr, mode, s{1}).'; hi(:, j) = idwt_(V(:, j).', D(:, j).', lr, hr, mode, s{1}).'; end, X = []; for i = 1:size(lo, 1), X(i, :) = idwt_(lo(i, :), hi(i, :), lr, hr, mode, s{2}); end
end
function l = wmaxlev(n, name)
    if ischar(name) || isstring(name), m = numel(wfilters(name)); else, m = numel(name); end, l = max(0, fix(log2(min(n(:)) / (m - 1)))); if m == 1, l = fix(log2(min(n(:)))); end
end
function y = wthresh(x, kind, t)
    switch lower(char(kind)), case 's', y = sign(x) .* max(abs(x) - t, 0); case 'h', y = x .* (abs(x) > t); otherwise, error('Wavelet:wthresh', 'The threshold is ''s'' (soft) or ''h'' (hard).'); end
end
function t = thselect(x, rule)
    x = x(:); n = numel(x);
    switch lower(char(rule))
        case 'sqtwolog', t = sqrt(2 * log(n)); case 'minimaxi', t = 0; if n > 32, t = 0.3936 + 0.1829 * log2(n); end
        case {'rigrsure', 'heursure'}
            s = sort(abs(x)) .^ 2; r = (n - 2 * (1:n).' + cumsum(s) + (n-1:-1:0).' .* s) / n; [~, i] = min(r); t = sqrt(s(i)); if strcmpi(rule, 'heursure'), h = sqrt(2 * log(n)); if (sum(x .^ 2) - n) / n < log2(n) ^ 1.5 / sqrt(n), t = h; else, t = min(h, t); end, end
        otherwise, error('Wavelet:thselect', 'The rule must be ''rigrsure'', ''heursure'', ''sqtwolog'' or ''minimaxi''.');
    end
end
function [y, C, C0] = wdenoise(x, varargin)
    x0 = x; [x, back] = sigcol_(x); n = size(x, 1); lev = []; if ~isempty(varargin) && isnumeric(varargin{1}), lev = varargin{1}; varargin(1) = []; end
    o = testopts_(struct('wavelet', 'sym4', 'denoisingmethod', 'UniversalThreshold', 'thresholdrule', 'soft', 'noiseestimate', 'LevelIndependent'), varargin); m = lower(char(o.denoisingmethod)); if ~any(strcmp(m, {'universalthreshold', 'sure', 'minimax'})), error('Wavelet:wdenoise', 'The method must be UniversalThreshold, SURE or Minimax.'); end
    r = lower(char(o.thresholdrule)); if ~any(strcmp(r, {'soft', 'hard'})), error('Wavelet:wdenoise', 'The threshold rule must be Soft or Hard.'); end
    if isempty(lev), lev = max(1, min(floor(log2(n)), wmaxlev(n, o.wavelet))); end, y = x;
    for c = 1:size(x, 2)
        [C, L] = wavedec(x(:, c), lev, o.wavelet); C0 = C; e = cumsum(L); s = median(abs(detcoef(C, L, 1))) / 0.6745;
        for k = 1:lev, i = e(lev-k+1)+1:e(lev-k+2); d = C(i); if strcmpi(o.noiseestimate, 'LevelDependent'), s = median(abs(d)) / 0.6745; end, if s == 0, continue, end
            switch m, case 'sure', t = thselect(d / s, 'rigrsure'); case 'minimax', t = thselect(zeros(n, 1), 'minimaxi'); otherwise, t = sqrt(2 * log(n)); end, C(i) = wthresh(d, r(1), t * s); end
        y(:, c) = waverec(C, L, o.wavelet);
    end
    if back, y = y.'; end
end
function w = modwt(x, varargin)
    % Undecimated transform: details of levels 1 to n, then the scaling coefficients, each in a row
    [lr, hr, n] = modwtargs_(varargin, numel(x)); x = double(x(:).'); N = numel(x); if N < 2, error('Wavelet:signal', 'The signal must be a vector.'); end, w = zeros(n + 1, N); X = fft(x); G = fft(wrap_(lr, N)); H = fft(wrap_(hr, N)); i = 0:N-1;
    for j = 1:n, q = mod(2 ^ (j - 1) * i, N) + 1; w(j, :) = real(ifft(X .* H(q))); X = X .* G(q); end, w(n + 1, :) = real(ifft(X));
end
function x = imodwt(w, varargin)
    [lr, hr] = modwtargs_(varargin, size(w, 2)); [n, N] = size(w); n = n - 1; G = fft(wrap_(lr, N)); H = fft(wrap_(hr, N)); i = 0:N-1; X = fft(w(n + 1, :)); for j = n:-1:1, q = mod(2 ^ (j - 1) * i, N) + 1; X = X .* conj(G(q)) + fft(w(j, :)) .* conj(H(q)); end, x = real(ifft(X));
end
function m = modwtmra(w, varargin)
    m = zeros(size(w)); for k = 1:size(w, 1), v = zeros(size(w)); v(k, :) = w(k, :); m(k, :) = imodwt(v, varargin{:}); end
end
function [lr, hr, n] = modwtargs_(args, N)
    name = 'sym4'; n = floor(log2(N)); for a = args, if ischar(a{1}) || isstring(a{1}), name = a{1}; elseif isscalar(a{1}), n = a{1}; if n < 1 || n ~= round(n) || n > floor(log2(N)), error('Wavelet:level', 'The level must be a whole number between 1 and %d.', floor(log2(N))); end, else, error('Wavelet:filters', 'Give the wavelet by its name.'); end, end
    [~, ~, lr, hr] = wfilters(name); lr = lr / sqrt(2); hr = hr / sqrt(2);
end
function y = wrap_(f, N), y = accumarray(mod((0:numel(f)-1).', N) + 1, f(:), [N 1]).'; end
function varargout = cwt(x, varargin)
    % Continuous transform with analytic wavelets; a sine of amplitude A shows about A.
    if ~isnumeric(x) || ~isvector(x) || numel(x) < 4 || ~isreal(x), error('Wavelet:signal', 'The signal must be a real vector with at least 4 samples.'); end
    [name, varargin, fs] = cwtargs_(varargin); o = testopts_(struct('voicesperoctave', 10, 'frequencylimits', [], 'extendsignal', true, 'timebandwidth', 60), varargin); x = double(x(:).'); N = numel(x); if o.timebandwidth <= 3, error('Wavelet:cwt', 'The time-bandwidth product must exceed 3.'); end
    [s, w0, sd] = cwtscales_(N, name, o.voicesperoctave, o.timebandwidth); f = w0 ./ s / (2 * pi); unit = fs; if isempty(fs), unit = 1; end
    if ~isempty(o.frequencylimits), l = sort(o.frequencylimits) / unit; if isempty(fs), l = l / 1; end, a = 2 ^ (1 / o.voicesperoctave); h = min(l(2), 0.5); s = w0 / (2 * pi * h) * a .^ (0:floor(log(h / max(l(1), 1e-9)) / log(a) + 1e-9)); f = w0 ./ s / (2 * pi); end
    p = 0; if o.extendsignal, p = floor(N / 2); x = [fliplr(x(1:p)), x, fliplr(x(end-p+1:end))]; end, M = numel(x); X = fft(x); w = 2 * pi * (0:M-1) / M; w(w > pi) = 0; T = zeros(numel(s), N);
    for k = 1:numel(s), y = ifft(X .* cwthat_(name, s(k) * w, o.timebandwidth)); T(k, :) = y(p+1:p+N); end
    f = f(:) * unit; d = min(1:N, N:-1:1) - 0.5; coi = min(w0 / (2 * pi) * sd ./ d, 0.5).' * unit;
    if nargout == 0, t = (0:N-1) / unit; pcolor(t, f, abs(T)); shading flat; set(gca, 'YScale', 'log'); hold on; plot(t, coi, 'w--'); hold off; xlabel('Time'); ylabel('Frequency'); title('Magnitude Scalogram'); colorbar; return, end, varargout = {T, f, coi};
end
function [name, args, fs] = cwtargs_(args)
    name = 'morse'; fs = []; k = 1; while k <= min(numel(args), 2), a = args{k}; if isnumeric(a) && isscalar(a), fs = a; args(k) = []; elseif (ischar(a) || isstring(a)) && any(strcmpi(a, {'morse', 'amor', 'bump'})), name = lower(char(a)); args(k) = []; elseif isa(a, 'duration'), fs = 1 / seconds(a); args(k) = []; else, break, end, end
    if ~isempty(fs) && ~(fs > 0), error('Wavelet:cwt', 'The sample rate must be positive.'); end
end
function h = cwthat_(name, w, P)
    h = zeros(size(w)); i = w > 0; w = w(i);
    switch name
        case 'morse', b = P / 3; w0 = (b / 3) ^ (1 / 3); h(i) = 2 * exp(b * log(w / w0) - w .^ 3 + w0 ^ 3);
        case 'amor', h(i) = 2 * exp(-(w - 6) .^ 2 / 2);
        otherwise, v = (w - 5) / 0.6; q = abs(v) < 1; y = zeros(size(w)); y(q) = 2 * exp(1 - 1 ./ (1 - v(q) .^ 2)); h(i) = y;
    end
end
function [s, w0, sd] = cwtscales_(N, name, nv, P)
    switch name, case 'morse', w0 = (P / 9) ^ (1 / 3); cut = 0.5; case 'amor', w0 = 6; cut = 0.1; otherwise, w0 = 5; cut = 0.1; end
    % Smallest scale: the wavelet has fallen to the cutoff at the Nyquist frequency; largest: two deviations of its width fit the signal.
    w = linspace(1e-6, 12, 40000); h = cwthat_(name, w, P); g = gradient(h, w); st = sqrt(sum(g .^ 2) / sum(h .^ 2)); sd = sqrt(2) * st; s0 = w(find(w > w0 & h <= 2 * cut, 1)) / pi;
    s1 = max(N / (2 * st), 2 * s0); s = s0 * 2 .^ ((0:floor(nv * log2(s1 / s0))) / nv);
end
function x = icwt(T, varargin)
    [name, args] = cwtargs_(varargin); k = cellfun(@(a) isnumeric(a), args); if ~isempty(k) && k(1), args(1) = []; end, if ~isempty(args) && isnumeric(args{1}), args(1) = []; end
    o = testopts_(struct('voicesperoctave', 10, 'signalmean', 0, 'timebandwidth', 60), args); w = linspace(-8, 5, 20001); C = trapz(w, cwthat_(name, exp(w), o.timebandwidth)); x = 2 * log(2) / o.voicesperoctave / C * real(sum(T, 1)) + o.signalmean;
end

% --- change points ---
function varargout = findchangepts(x, varargin)
    o = testopts_(struct('statistic', 'mean', 'maxnumchanges', [], 'minthreshold', [], 'mindistance', []), varargin); if ~isnumeric(x) || ~isvector(x) || ~isreal(x), error('signal:findchangepts:input', 'The signal must be a real vector.'); end
    kind = find(strcmpi(o.statistic, {'mean', 'rms', 'std', 'linear'})); if isempty(kind), error('signal:findchangepts:statistic', 'The statistic must be ''mean'', ''rms'', ''std'' or ''linear''.'); end
    if ~isempty(o.maxnumchanges) && ~isempty(o.minthreshold), error('signal:findchangepts:both', 'Give either MaxNumChanges or MinThreshold, not both.'); end
    K = 1; b = 0; if ~isempty(o.maxnumchanges), K = o.maxnumchanges; elseif ~isempty(o.minthreshold), K = 0; b = o.minthreshold; end, if ~(b >= 0) || K < 0 || K ~= round(K), error('signal:findchangepts:count', 'The number of changes and the threshold must not be negative.'); end
    m = 1 + (kind > 2); if ~isempty(o.mindistance), m = max(m, o.mindistance); end, y = double(x(:)); [i, r] = changepts_(y - mean(y) * (kind ~= 2), kind, K, b, m, ~isempty(o.minthreshold)); if isrow(x), i = i.'; end
    if nargout == 0, plot(x); hold on; for k = i(:).', xline(k, 'g'); end, hold off; title(sprintf('Number of changes: %d, total residual error: %g', numel(i), r)); return, end, varargout = {i, r};
end
