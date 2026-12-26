% Tracking filters and a tracker, one class after the other, cut like phased.m.
classdef Filter_ < handle
    properties
        State = [0; 0; 0; 0]
        StateCovariance = 1
        ProcessNoise = 1
        MeasurementNoise = 1
    end
    methods
        function f = clone(obj)
            f = copyinto_(obj, feval(class(obj)));
        end
        function [e, s] = residual(obj, z)
            [zp, s] = expected_(obj); if numel(z) ~= numel(zp), error('fusion:filter:Measurement', 'The measurement must have %d elements.', numel(zp)); end
            e = z(:) - zp;
        end
        function d = distance(obj, z)
            % Of measurements as columns, or as the rows of a matrix; normalized, with the size of the covariance.
            [zp, s] = expected_(obj); if size(z, 2) ~= numel(zp) || isvector(z) && size(z, 1) == numel(zp), z = z.'; end
            e = z.' - zp; d = (sum(e .* (s \ e), 1) + log(det(s))).';
        end
        function l = likelihood(obj, z), [e, s] = residual(obj, z); l = exp(-(e.' * (s \ e)) / 2) / sqrt(det(2 * pi * s)); end
        function update_(obj, z, pxz)
            [e, s] = residual(obj, z); k = pxz / s; obj.State(:) = obj.State(:) + k * e; p = obj.StateCovariance - k * s * k.'; obj.StateCovariance = (p + p.') / 2;
        end
    end
    methods (Access = protected)
        function set_(obj, a)
            if mod(numel(a), 2), error('fusion:filter:Option', 'Options come as names and values.'); end
            for k = 1:2:numel(a), obj.(a{k}) = a{k + 1}; end
            obj.StateCovariance = noisesize_(obj.StateCovariance, numel(obj.State), 'StateCovariance');
        end
        function f = copyinto_(obj, f), n = properties(obj); for k = 1:numel(n), f.(n{k}) = obj.(n{k}); end, end
    end
end
classdef trackingKF < Filter_
    properties
        MotionModel = '2D Constant Velocity'
        StateTransitionModel = []
        MeasurementModel = []
        ControlModel = []
    end
    methods
        function obj = trackingKF(varargin)
            a = varargin; if numel(a) >= 2 && isnumeric(a{1}), a = [{'MotionModel', 'Custom', 'StateTransitionModel', a{1}, 'MeasurementModel', a{2}} a(3:end)]; end
            for k = 1:2:numel(a) - 1, if strcmpi(a{k}, 'MotionModel'), obj.MotionModel = char(a{k + 1}); [n, per] = model_(obj); if n, obj.State = zeros(n * per, 1); end, end, end
            if ~any(strcmpi(a(1:2:end), 'State')) && strcmpi(obj.MotionModel, 'Custom'), k = find(strcmpi(a(1:2:end), 'StateTransitionModel')); if ~isempty(k), obj.State = zeros(size(a{2 * k}, 1), 1); end, end
            set_(obj, a);
            [n, per] = model_(obj);
            if n
                if numel(obj.State) ~= n * per, error('fusion:trackingKF:State', 'The state of this motion model has %d elements.', n * per); end
                h = zeros(1, per); h(1) = 1; obj.MeasurementModel = kron(eye(n), h); obj.StateTransitionModel = step_(obj, 1);
            elseif isempty(obj.StateTransitionModel) || isempty(obj.MeasurementModel), error('fusion:trackingKF:Model', 'A custom model needs StateTransitionModel and MeasurementModel.');
            end
        end
        function [x, p] = predict(obj, varargin)
            [n, per] = model_(obj); f = obj.StateTransitionModel; m = numel(obj.State); q = obj.ProcessNoise; u = 0;
            if n
                dt = 1; if nargin > 1, dt = varargin{1}; end
                [f, g] = step_(obj, dt); if isscalar(q) || size(q, 1) == n, q = g * noisesize_(q, n, 'ProcessNoise') * g.'; end
            elseif nargin > 1, u = obj.ControlModel * varargin{1}(:);
            end
            obj.State(:) = f * obj.State(:) + u; p = f * obj.StateCovariance * f.' + noisesize_(q, m, 'ProcessNoise'); obj.StateCovariance = (p + p.') / 2; x = obj.State; p = obj.StateCovariance;
        end
        function [x, p] = correct(obj, z), update_(obj, z, obj.StateCovariance * obj.MeasurementModel.'); x = obj.State; p = obj.StateCovariance; end
        function [z, s] = expected_(obj)
            h = obj.MeasurementModel; z = h * obj.State(:); s = h * obj.StateCovariance * h.' + noisesize_(obj.MeasurementNoise, numel(z), 'MeasurementNoise');
        end
        function [n, per] = model_(obj)
            n = 0; per = 0; if strcmpi(obj.MotionModel, 'Custom'), return; end
            k = find(strcmpi(obj.MotionModel, {'1D Constant Velocity', '2D Constant Velocity', '3D Constant Velocity', '1D Constant Acceleration', '2D Constant Acceleration', '3D Constant Acceleration'}));
            if isempty(k), error('fusion:trackingKF:Model', 'Unknown motion model ''%s''.', obj.MotionModel); end
            n = mod(k - 1, 3) + 1; per = 2 + (k > 3);
        end
        function [f, g] = step_(obj, dt), [~, per] = model_(obj); if per == 2, [f, g] = constveljac(obj.State, dt); else, [f, g] = constaccjac(obj.State, dt); end, end
    end
end
classdef FcnFilter_ < Filter_
    properties
        StateTransitionFcn = @constvel
        MeasurementFcn = @cvmeas
        HasAdditiveProcessNoise = true
    end
    methods (Access = protected)
        function start_(obj, a)
            if numel(a) >= 3 && ~ischar(a{1}) && ~isstring(a{1}), obj.StateTransitionFcn = a{1}; obj.MeasurementFcn = a{2}; obj.State = a{3}; a(1:3) = []; end
            set_(obj, a); obj.StateTransitionFcn = fcn_(obj.StateTransitionFcn); obj.MeasurementFcn = fcn_(obj.MeasurementFcn);
        end
    end
end
classdef trackingEKF < FcnFilter_
    properties
        StateTransitionJacobianFcn = []
        MeasurementJacobianFcn = []
    end
    methods
        function obj = trackingEKF(varargin), start_(obj, varargin); end
        function [x, p] = predict(obj, varargin)
            x = obj.State(:); f = obj.StateTransitionFcn; j = obj.StateTransitionJacobianFcn; q = obj.ProcessNoise;
            if obj.HasAdditiveProcessNoise
                if isempty(j), a = numjac_(@(x) f(x, varargin{:}), x); else, a = feval(j, x, varargin{:}); end
                y = f(x, varargin{:}); q = noisesize_(q, numel(x), 'ProcessNoise');
            else
                w = zeros(size(q, 1), 1); y = f(x, w, varargin{:});
                if isempty(j), a = numjac_(@(x) f(x, w, varargin{:}), x); g = numjac_(@(w) f(x, w, varargin{:}), w); else, [a, g] = feval(j, x, w, varargin{:}); end
                q = g * q * g.';
            end
            obj.State(:) = y; p = a * obj.StateCovariance * a.' + q; obj.StateCovariance = (p + p.') / 2; x = obj.State; p = obj.StateCovariance;
        end
        function [x, p] = correct(obj, z), h = jacobian_(obj); update_(obj, z, obj.StateCovariance * h.'); x = obj.State; p = obj.StateCovariance; end
        function h = jacobian_(obj), j = obj.MeasurementJacobianFcn; if isempty(j), h = numjac_(obj.MeasurementFcn, obj.State(:)); else, h = feval(j, obj.State(:)); end, end
        function [z, s] = expected_(obj)
            f = obj.MeasurementFcn; z = f(obj.State(:)); z = z(:); h = jacobian_(obj); s = h * obj.StateCovariance * h.' + noisesize_(obj.MeasurementNoise, numel(z), 'MeasurementNoise');
        end
    end
end
classdef trackingUKF < FcnFilter_
    properties
        Alpha = 1e-3
        Beta = 2
        Kappa = 0
    end
    methods
        function obj = trackingUKF(varargin), start_(obj, varargin); end
        function [x, p] = predict(obj, varargin)
            f = obj.StateTransitionFcn; q = obj.ProcessNoise; n = numel(obj.State);
            if obj.HasAdditiveProcessNoise, [y, p] = through_(obj, @(x) f(x, varargin{:}), obj.State(:), obj.StateCovariance); p = p + noisesize_(q, n, 'ProcessNoise');
            else, m = size(q, 1); [y, p] = through_(obj, @(x) f(x(1:n), x(n + 1:end), varargin{:}), [obj.State(:); zeros(m, 1)], blkdiag(obj.StateCovariance, q));
            end
            obj.State(:) = y; obj.StateCovariance = (p + p.') / 2; x = obj.State; p = obj.StateCovariance;
        end
        function [x, p] = correct(obj, z), [~, ~, c] = through_(obj, obj.MeasurementFcn, obj.State(:), obj.StateCovariance); update_(obj, z, c); x = obj.State; p = obj.StateCovariance; end
        function [z, s] = expected_(obj), [z, s] = through_(obj, obj.MeasurementFcn, obj.State(:), obj.StateCovariance); s = s + noisesize_(obj.MeasurementNoise, numel(z), 'MeasurementNoise'); end
        function [y, p, c] = through_(obj, f, x, px)
            n = numel(x); l = obj.Alpha ^ 2 * (n + obj.Kappa) - n; r = sqrt(n + l) * semiroot_(px); s = [zeros(n, 1), r, -r];
            y0 = f(x); y0 = y0(:); d = zeros(numel(y0), 2 * n + 1); for k = 2:2 * n + 1, v = f(x + s(:, k)); d(:, k) = v(:) - y0; end
            % Differences from the middle point keep the digits that tiny spreads would lose.
            w = [l / (n + l), repmat(1 / (2 * (n + l)), 1, 2 * n)]; m = d * w.'; y = y0 + m; w(1) = w(1) + 1 - obj.Alpha ^ 2 + obj.Beta; e = d - m; p = (e .* w) * e.'; c = (s .* w) * e.';
        end
    end
end
classdef objectDetection
    properties
        Time = 0
        Measurement = 0
        MeasurementNoise = 1
        SensorIndex = 1
        ObjectClassID = 0
        ObjectAttributes = {}
    end
    methods
        function obj = objectDetection(time, z, varargin)
            if nargin < 2, error('fusion:detection:Arguments', 'A detection needs a time and a measurement.'); end
            obj.Time = time; obj.Measurement = z; obj.MeasurementNoise = eye(numel(z)); for k = 1:2:numel(varargin) - 1, obj.(varargin{k}) = varargin{k + 1}; end
        end
    end
end
classdef trackerGNN < matlab.System
    % Global nearest neighbours with one hypothesis and confirmation by counting.
    properties
        FilterInitializationFcn = 'initcvekf'
        AssignmentThreshold = 30
        ConfirmationThreshold = [2 3]
        DeletionThreshold = [5 5]
        MaxNumTracks = 100
    end
    properties (Access = private)
        T = {}
        Last = 0
        Next = 1
    end
    methods
        function obj = trackerGNN(varargin), setProperties(obj, nargin, varargin{:}); end
        function f = getTrackFilter_(obj, k), f = obj.T{k}.Filter; end
    end
    methods (Access = protected)
        function resetImpl(obj), obj.T = {}; obj.Next = 1; obj.Last = -Inf; end
        function [sure, maybe, all] = stepImpl(obj, d, t)
            if ~iscell(d), d = num2cell(d); end
            if ~(t > obj.Last), error('fusion:trackerGNN:Time', 'The time must grow with each step.'); end
            for k = 1:numel(obj.T), predict(obj.T{k}.Filter, t - obj.Last); obj.T{k}.Age = obj.T{k}.Age + 1; end
            obj.Last = t; n = numel(obj.T); m = numel(d); c = zeros(n, m);
            for i = 1:n, for j = 1:m, c(i, j) = distance(obj.T{i}.Filter, d{j}.Measurement(:).'); end, end
            a = min(obj.AssignmentThreshold); c(c > a) = Inf; low = min([c(:); 0]); [pairs, ~, over] = assignmunkres(c - low, (a - low + 1e-6) / 2);
            hit = false(1, n);
            for k = 1:size(pairs, 1), i = pairs(k, 1); q = d{pairs(k, 2)}; obj.T{i}.Filter.MeasurementNoise = q.MeasurementNoise; correct(obj.T{i}.Filter, q.Measurement); hit(i) = true; end
            for i = 1:n
                h = [hit(i), obj.T{i}.History]; obj.T{i}.History = h(1:min(end, 50)); w = obj.ConfirmationThreshold;
                if sum(h(1:min(end, w(end)))) >= w(1), obj.T{i}.IsConfirmed = true; end
            end
            for j = over(:).'
                if numel(obj.T) >= obj.MaxNumTracks, warning('fusion:trackerGNN:Full', 'The largest number of tracks is reached.'); break; end
                obj.T{end + 1} = struct('Filter', feval(obj.FilterInitializationFcn, d{j}), 'TrackID', obj.Next, 'Age', 1, 'History', true, 'IsConfirmed', obj.ConfirmationThreshold(1) <= 1); obj.Next = obj.Next + 1;
            end
            % Confirmed tracks go after enough misses, others as soon as they cannot be confirmed any more.
            w = obj.DeletionThreshold; v = obj.ConfirmationThreshold; keep = true(1, numel(obj.T));
            for i = 1:numel(obj.T)
                h = obj.T{i}.History; r = h(1:min(end, w(end))); if obj.T{i}.IsConfirmed, keep(i) = sum(~r) < w(1); else, keep(i) = sum(~h(1:min(end, v(end)))) <= v(end) - v(1); end
            end
            obj.T = obj.T(keep); all = struct('TrackID', {}, 'UpdateTime', {}, 'Age', {}, 'State', {}, 'StateCovariance', {}, 'IsConfirmed', {}, 'IsCoasted', {});
            for i = 1:numel(obj.T), q = obj.T{i}; all(i, 1) = struct('TrackID', q.TrackID, 'UpdateTime', t, 'Age', q.Age, 'State', q.Filter.State, 'StateCovariance', q.Filter.StateCovariance, 'IsConfirmed', q.IsConfirmed, 'IsCoasted', ~q.History(1)); end
            if isempty(all), sure = all; maybe = all; else, sure = all([all.IsConfirmed]); maybe = all(~[all.IsConfirmed]); end
        end
    end
end
