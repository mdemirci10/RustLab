classdef iddata
    % Measured signals in the time domain for system identification.
    properties
        OutputData = zeros(0, 0)
        InputData = zeros(0, 0)
        Ts = 1
        Tstart = 0
        OutputName = {}
        InputName = {}
        TimeUnit = 'seconds'
        Name = ''
    end
    methods
        function z = iddata(y, u, ts, varargin)
            if nargin == 0, return, end
            if nargin < 2, u = []; end
            if nargin < 3, ts = 1; end
            if isa(y, 'iddata'), z = y; return, end
            if ~isnumeric(y) || ~isnumeric(u), error('Ident:iddata:data', 'The output and input data must be numeric matrices with a row for each sample.'); end
            if isrow(y), y = y(:); end
            if isrow(u), u = u(:); end
            if isempty(u), u = zeros(size(y, 1), 0); end
            if isempty(y), y = zeros(size(u, 1), 0); end
            if size(y, 1) ~= size(u, 1), error('Ident:iddata:size', 'The output and the input must have the same number of samples.'); end
            if isempty(ts), ts = 1; end
            if ~isscalar(ts) || ~isnumeric(ts) || ~(ts > 0), error('Ident:iddata:Ts', 'The sample time must be a positive number.'); end
            z.OutputData = double(y); z.InputData = double(u); z.Ts = ts; z.Tstart = ts;
            z.OutputName = arrayfun(@(k) sprintf('y%d', k), 1:size(y, 2), 'UniformOutput', false).'; z.InputName = arrayfun(@(k) sprintf('u%d', k), 1:size(u, 2), 'UniformOutput', false).';
            for k = 1:2:numel(varargin), z.(iddname_(varargin{k})) = varargin{k+1}; end
        end
        function varargout = subsref(z, s)
            if strcmp(s(1).type, '()')
                i = s(1).subs; y = z.OutputData; u = z.InputData; t = 1:size(y, 1); t = t(i{1}); r = z;
                if numel(t) > 1 && any(diff(t) ~= t(2) - t(1)), error('Ident:iddata:index', 'The samples must be evenly spaced.'); end
                j = ':'; if numel(i) > 1, j = i{2}; end
                k = ':'; if numel(i) > 2, k = i{3}; end
                r.OutputData = y(t, j); r.InputData = u(t, k); r.OutputName = z.OutputName(j); r.InputName = z.InputName(k);
                if ~isempty(t), r.Tstart = z.Tstart + (t(1) - 1) * z.Ts; end
                if numel(t) > 1, r.Ts = z.Ts * (t(2) - t(1)); end
            elseif strcmp(s(1).type, '.')
                n = s(1).subs;
                if any(strcmpi(n, {'SamplingInstants', 't'})), r = z.Tstart + (0:size(z.OutputData, 1) - 1).' * z.Ts;
                elseif ismethod(z, n) && ~isprop(z, n), r = feval(n, z);
                else, r = builtin('subsref', z, substruct('.', iddname_(n))); end
            else, error('Ident:iddata:brace', 'Data objects cannot be indexed with braces.');
            end
            if numel(s) > 1, r = subsref(r, s(2:end)); end
            varargout{1} = r;
        end
        function z = subsasgn(z, s, v)
            if ~strcmp(s(1).type, '.'), error('Ident:iddata:assign', 'Assign to the properties y and u of the data.'); end
            n = iddname_(s(1).subs); if numel(s) > 1, v = subsasgn(builtin('subsref', z, substruct('.', n)), s(2:end), v); end
            z = builtin('subsasgn', z, substruct('.', n), v);
        end
        function varargout = size(z, d)
            s = [size(z.OutputData, 1), size(z.OutputData, 2), size(z.InputData, 2)];
            if nargin > 1, varargout{1} = s(d); elseif nargout > 1, varargout = num2cell(s(1:nargout)); else, varargout{1} = s; end
        end
        function n = length(z), n = size(z.OutputData, 1); end
        function r = detrend(z, varargin), r = z; r.OutputData = detrend(z.OutputData, varargin{:}); if ~isempty(z.InputData), r.InputData = detrend(z.InputData, varargin{:}); end, end
        function r = vertcat(z, varargin)
            r = z; for k = 1:numel(varargin), r.OutputData = [r.OutputData; varargin{k}.OutputData]; r.InputData = [r.InputData; varargin{k}.InputData]; end
        end
        function r = resample(z, p, q), r = z; r.OutputData = resample(z.OutputData, p, q); r.InputData = resample(z.InputData, p, q); r.Ts = z.Ts * q / p; end
        function plot(z, varargin)
            t = z.Tstart + (0:size(z.OutputData, 1) - 1).' * z.Ts; two = ~isempty(z.InputData); if two, subplot(2, 1, 1); end
            plot(t, z.OutputData, varargin{:}); title('Input-Output Data'); ylabel(strjoin(z.OutputName(:).', ', '));
            if two, subplot(2, 1, 2); stairs(t, z.InputData); ylabel(strjoin(z.InputName(:).', ', ')); end, xlabel(['Time (' z.TimeUnit ')']);
        end
        function disp(z)
            fprintf('Time domain data set with %d samples.\nSample time: %g %s\n\nOutputs: %s\n', size(z.OutputData, 1), z.Ts, z.TimeUnit, strjoin(cellstr(z.OutputName).', ', '));
            if ~isempty(z.InputName), fprintf('Inputs:  %s\n', strjoin(cellstr(z.InputName).', ', ')); end
        end
    end
end
function n = iddname_(n)
    all = {'OutputData', 'InputData', 'Ts', 'Tstart', 'OutputName', 'InputName', 'TimeUnit', 'Name'}; n = char(n);
    if strcmpi(n, 'y'), n = 'OutputData'; elseif strcmpi(n, 'u'), n = 'InputData'; end
    k = find(strcmpi(n, all), 1); if isempty(k), error('MATLAB:noSuchMethodOrField', 'Unrecognized method, property, or field ''%s'' for class ''iddata''.', n); end, n = all{k};
end
