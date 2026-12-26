classdef KalmanFilter < handle
    properties, State = 0; StateCovariance = 1; ProcessNoise = 1; MeasurementNoise = 1; StateTransitionModel = 1; MeasurementModel = 1; ControlModel = []; end
    methods
        function k = KalmanFilter(A, H, varargin)
            if ~nargin, return, end, k.StateTransitionModel = double(A); k.MeasurementModel = double(H); if mod(numel(varargin), 2), k.ControlModel = double(varargin{1}); varargin(1) = []; end, n = size(A, 1); m = size(H, 1);
            o = imoptions_(struct('State', 0, 'StateCovariance', 1, 'ProcessNoise', 1, 'MeasurementNoise', 1), varargin); full = @(v, n) reshape(v .* ones(n), n, n); if isscalar(o.State), o.State = o.State * ones(n, 1); end, k.State = double(o.State(:));
            if isscalar(o.StateCovariance), o.StateCovariance = o.StateCovariance * eye(n); end, if isscalar(o.ProcessNoise), o.ProcessNoise = o.ProcessNoise * eye(n); end, if isscalar(o.MeasurementNoise), o.MeasurementNoise = o.MeasurementNoise * eye(m); end
            k.StateCovariance = double(o.StateCovariance); k.ProcessNoise = double(o.ProcessNoise); k.MeasurementNoise = double(o.MeasurementNoise);
        end
        function [z, x, P] = predict(k, u)
            A = k.StateTransitionModel; k.State = A * k.State; if nargin > 1, k.State = k.State + k.ControlModel * u(:); end, k.StateCovariance = A * k.StateCovariance * A.' + k.ProcessNoise; x = k.State.'; P = k.StateCovariance; z = (k.MeasurementModel * k.State).';
        end
        function [z, x, P] = correct(k, z)
            H = k.MeasurementModel; P = k.StateCovariance; S = H * P * H.' + k.MeasurementNoise; G = P * H.' / S; k.State = k.State + G * (double(z(:)) - H * k.State); k.StateCovariance = P - G * H * P; x = k.State.'; P = k.StateCovariance; z = (H * k.State).';
        end
        function d = distance(k, z)
            H = k.MeasurementModel; S = H * k.StateCovariance * H.' + k.MeasurementNoise; r = double(z) - (H * k.State).'; d = sum((r / S) .* r, 2) + log(det(S));
        end
    end
end
