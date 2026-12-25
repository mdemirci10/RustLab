classdef pid < lti
    % PID controller Kp + Ki/s + Kd s/(Tf s + 1) in parallel form.
    properties
        Kp = 1
        Ki = 0
        Kd = 0
        Tf = 0
    end
    methods
        function g = pid(kp, ki, kd, tf, varargin)
            if nargin == 0, return, end
            if isobject(kp)
                [g.Kp, g.Ki, g.Kd, g.Tf] = pidfrom_(kp);
                g.Ts = kp.Ts;
                return
            end
            g.Kp = kp;
            if nargin > 1, g.Ki = ki; end
            if nargin > 2, g.Kd = kd; end
            if nargin > 3, g.Tf = tf; end
            v = [g.Kp g.Ki g.Kd g.Tf];
            if numel(v) ~= 4 || ~isnumeric(v) || ~isreal(v), error('Control:ltiobject:pid1', 'The gains must be real numbers.'); end
            [g.Ts, rest] = ltiopts_(varargin);
            g = set(g, rest{:});
        end
        function [p, i, d, t, ts] = piddata(g)
            p = g.Kp; i = g.Ki; d = g.Kd; t = g.Tf; ts = g.Ts;
        end
    end
end
