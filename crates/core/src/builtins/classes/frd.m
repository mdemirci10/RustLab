classdef frd < lti
    % Frequency response data: outputs x inputs x frequencies.
    properties
        ResponseData = zeros(1, 1, 0)
        Frequency = zeros(0, 1)
        FrequencyUnit = 'rad/TimeUnit'
    end
    methods
        function g = frd(h, w, varargin)
            if nargin == 0, return, end
            if isa(h, 'lti')
                if nargin < 2
                    if ~isa(h, 'frd'), error('Control:ltiobject:frd', 'Give the frequencies at which the model is evaluated.'); end
                    w = h.Frequency;
                end
                w = double(w(:)); g.ResponseData = freqresp(h, w); g.Ts = h.Ts; g.Frequency = w;
                return
            end
            if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
            w = double(w(:)); h = double(h);
            if isvector(h) && numel(h) == numel(w), h = reshape(h, 1, 1, []); end
            if size(h, 3) ~= numel(w), error('Control:ltiobject:frd1', 'The response data must have as many values as there are frequencies.'); end
            if ~isreal(w) || any(w < 0) || numel(unique(w)) ~= numel(w), error('Control:ltiobject:frd2', 'The frequencies must be nonnegative and distinct.'); end
            [w, i] = sort(w); [ts, rest] = ltiopts_(varargin);
            g.ResponseData = h(:, :, i); g.Frequency = w; g.Ts = ts;
            for k = 1:2:numel(rest)
                if strcmpi(rest{k}, 'FrequencyUnit') || strcmpi(rest{k}, 'Units')
                    if any(strcmpi(rest{k+1}, {'Hz', 'cycles/TimeUnit'})), g.Frequency = 2 * pi * w; end
                else, g = set(g, rest{k:k+1});
                end
            end
        end
        function g = fselect(g, a, b)
            if nargin > 2, a = find(g.Frequency >= a & g.Frequency <= b); end
            g.ResponseData = g.ResponseData(:, :, a); g.Frequency = g.Frequency(a);
        end
        function [h, w] = frdata(g, v)
            h = g.ResponseData; w = g.Frequency; if nargin > 1 && size(h, 1) * size(h, 2) == 1, h = h(:); end
        end
        function g = frdfun(g, f), g.ResponseData = f(g.ResponseData); end
        function g = abs(g), g.ResponseData = abs(g.ResponseData); end
        function k = dcgain(g), k = NaN(size(g)); end
        function c = mpower(a, n)
            if n ~= round(n), error('The exponent must be a whole number.'); end
            c = frd(repmat(eye(size(a, 1)), [1 1 numel(a.Frequency)]), a.Frequency); c.Ts = a.Ts;
            for k = 1:abs(n), c = c * a; end
            if n < 0, c = inv(c); end
        end
        function [n, w] = norm(a, kind)
            if nargin < 2 || isequal(kind, 2), error('Control:analysis:frdnorm', 'Frequency response data has only the norm Inf.'); end
            [n, k] = max(sigma(a)(1, :)); w = a.Frequency(k);
        end
        function varargout = margin(g, varargin)
            if ~isequal(size(g), [1 1]), error('Control:analysis:margin', 'The model must have one input and one output.'); end
            [m, p, w] = bode(g); r = cell(1, 4); [r{:}] = margindata_(m(:), p(:), w);
            if nargout == 0, bode(g); title(sprintf('Gm = %.3g dB (at %.3g rad/s),  Pm = %.3g deg (at %.3g rad/s)', 20 * log10(r{1}), r{3}, r{2}, r{4})); else, varargout = r(1:nargout); end
        end
        function disp(g)
            s = size(g); fprintf('  Frequency response data: %d outputs, %d inputs, %d frequencies\n\n', s(1), s(2), numel(g.Frequency));
            if prod(s) == 1
                fprintf('    Frequency (rad/s)    Response\n    -----------------    --------\n'); n = numel(g.Frequency);
                for k = 1:min(n, 20), h = g.ResponseData(k); fprintf('    %17.4g    %.4g %s %.4gi\n', g.Frequency(k), real(h), char(43 + 2 * (imag(h) < 0)), abs(imag(h))); end
                if n > 20, fprintf('    ... %d more\n', n - 20); end
            end
            if g.Ts, fprintf('\nDiscrete-time frequency response.\n'); else, fprintf('\nContinuous-time frequency response.\n'); end
        end
    end
end
