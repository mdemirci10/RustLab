classdef idmodel < lti
    % What identified models have in common; plainmodel gives them as tf or ss.
    properties
        NoiseVariance = 1
        Report = struct()
        Covariance = []
    end
    methods
        function [p, sd] = getpvec(m), p = idparams_(m); if isempty(m.Covariance), sd = []; else, sd = sqrt(diag(m.Covariance)); end, end
        function n = nparams(m), n = numel(idparams_(m)); end
        function c = getcov(m), c = m.Covariance; end
        function present(m), disp(m); [p, sd] = getpvec(m); if ~isempty(sd), fprintf('Parameters and standard deviations:\n'); fprintf('  %12.5g  +/- %.3g\n', [p, sd].'); end, end
        function y = sim(m, u, varargin), y = idsim_(m, u); end
        function y = predict(m, z, varargin), y = idpredict_(m, z, varargin{:}); end
        function varargout = forecast(m, z, n, varargin), [varargout{1:max(nargout, 1)}] = idforecast_(m, z, n, varargin{:}); end
    end
end
