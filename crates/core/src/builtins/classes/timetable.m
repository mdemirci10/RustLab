classdef timetable < tabular_
    methods
        function T = timetable(varargin)
            T.dimnames = {'Time', 'Variables'};
            T.times = datetime(zeros(0, 1));
            if nargin == 0, return, end
            names = arg_names_(); a = varargin;
            if isa(a{1}, 'mstime_')
                t = a{1}; a(1) = []; if ~isempty(names{1}), T.dimnames{1} = names{1}; end, names(1) = [];
            else
                t = []; step = []; start = seconds(0);
                k = 1;
                while k < numel(a)
                    if istext_(a{k}) && ~iscell(a{k}) && isrow(char(a{k}))
                        hit = true;
                        switch lower(char(a{k}))
                            case 'rowtimes', t = a{k + 1};
                            case 'timestep', step = a{k + 1};
                            case 'samplerate', step = seconds(1 / a{k + 1});
                            case 'starttime', start = a{k + 1};
                            otherwise, hit = false;
                        end
                        if hit, a(k:k + 1) = []; names(k:min(k + 1, numel(names))) = []; continue, end
                    end
                    k = k + 1;
                end
                if isempty(t)
                    if isempty(step), error('MATLAB:timetable:NoTimeVector', 'Specify the row times as the first argument, or with ''RowTimes'', ''TimeStep'' or ''SampleRate''.'); end
                    t = start + (0:size(a{1}, 1) - 1).' .* step;
                end
            end
            T = build_(T, a, names);
            if isempty(T.data), T.rows = numel(t); end
            if numel(t) ~= T.rows, error('MATLAB:timetable:UnequalRows', 'The number of row times must match the number of rows.'); end
            T.times = t(:);
        end
    end
end
