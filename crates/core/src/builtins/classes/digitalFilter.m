classdef digitalFilter
    % A designed filter, from designfilt: second-order sections, or one row of FIR coefficients.
    properties (SetAccess = private)
        Coefficients = 1
        FrequencyResponse = ''
        ImpulseResponse = ''
        DesignMethod = ''
        SampleRate = 2
        FilterOrder = 0
        Specifications = struct()
    end
    methods
        function d = digitalFilter(c, kind, imp, method, fs, spec)
            if nargin == 0, return, end
            d.Coefficients = c; d.FrequencyResponse = kind; d.ImpulseResponse = imp; d.DesignMethod = method; d.SampleRate = fs; d.Specifications = spec; d.FilterOrder = filtord(d);
        end
        function r = isfir(d), r = strcmp(d.ImpulseResponse, 'fir'); end
        function [b, a] = tf(d), if isfir(d), b = d.Coefficients; a = 1; else, [b, a] = sos2tf(d.Coefficients); end, end
        function [z, p, k] = zpk(d), if isfir(d), [z, p, k] = tf2zp(d.Coefficients, 1); else, [z, p, k] = sos2zp(d.Coefficients); end, end
        function [s, g] = sos(d), if isfir(d), s = tf2sos(d.Coefficients, 1); else, s = d.Coefficients; end, g = 1; end
        function n = filtord(d), if isfir(d), n = numel(d.Coefficients) - 1; else, s = d.Coefficients; n = sum(2 - (s(:, 3) == 0 & s(:, 6) == 0)); end, end
        function r = isstable(d), r = true; if ~isfir(d), [~, p] = zpk(d); r = all(abs(p) < 1); end, end
        function r = islinphase(d), b = d.Coefficients; r = isfir(d) && (norm(b - fliplr(b)) < 1e-9 * norm(b) || norm(b + fliplr(b)) < 1e-9 * norm(b)); end
        function r = isminphase(d), z = zpk(d); r = isstable(d) && all(abs(z) <= 1); end
        function y = filter(d, x, varargin), if isfir(d), y = filter(d.Coefficients, 1, x, varargin{:}); else, y = sosfilt(d.Coefficients, x); end, end
        function y = filtfilt(d, x), if isfir(d), y = filtfilt(d.Coefficients, 1, x); else, y = filtfilt([d.Coefficients; 1 0 0 1 0 0], 1, x); end, end
        function y = fftfilt(d, x), if ~isfir(d), error('signal:designfilt:fir', 'fftfilt needs an FIR filter.'); end, y = fftfilt(d.Coefficients, x); end
        function varargout = freqz(d, n, fs, varargin)
            if nargin < 2 || isempty(n), n = 512; end
            if nargin < 3, fs = d.SampleRate; if fs == 2, fs = []; end, end
            s = sos_(d); h = 1; for k = 1:size(s, 1), q = size(s, 2) / 2; [g, w] = freqz(s(k, 1:q), s(k, q+1:end), n, fs); h = h .* g; end
            if nargout, varargout = {h, w}; return, end
            f = w; l = 'Frequency (Hz)'; if isempty(fs), f = w / pi; l = 'Normalized Frequency (\times\pi rad/sample)'; end
            subplot(2, 1, 1); plot(f, 20 * log10(abs(h))); grid on; xlabel(l); ylabel('Magnitude (dB)'); subplot(2, 1, 2); plot(f, unwrap(angle(h)) * 180 / pi); grid on; xlabel(l); ylabel('Phase (degrees)');
        end
        function varargout = grpdelay(d, varargin), [b, a] = tf(d); [varargout{1:nargout}] = grpdelay(b, a, varargin{:}); end
        function varargout = phasez(d, varargin), [b, a] = tf(d); [varargout{1:nargout}] = phasez(b, a, varargin{:}); end
        function varargout = impz(d, varargin), [b, a] = tf(d); [varargout{1:nargout}] = impz(b, a, varargin{:}); end
        function varargout = stepz(d, varargin), [b, a] = tf(d); [varargout{1:nargout}] = stepz(b, a, varargin{:}); end
        function varargout = zplane(d), [z, p] = zpk(d); [varargout{1:nargout}] = zplane(z, p); end
        function fvtool(d, varargin), freqz(d); end
        function info(d), disp(d); end
        function disp(d)
            fprintf('  digitalFilter with properties:\n\n    Response: %s%s, order %d, method %s\n    SampleRate: %g\n', d.FrequencyResponse, d.ImpulseResponse, d.FilterOrder, d.DesignMethod, d.SampleRate);
            f = fieldnames(d.Specifications); for k = 1:numel(f), v = d.Specifications.(f{k}); if isnumeric(v) && isscalar(v), fprintf('    %s: %g\n', f{k}, v); end, end
        end
    end
end
function s = sos_(d), if isfir(d), b = d.Coefficients; s = [b, 1, zeros(1, numel(b) - 1)]; else, s = d.Coefficients; end, end
