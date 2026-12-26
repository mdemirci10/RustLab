% System objects of phased arrays and radar, one class after the other. The program cuts
% this file at each line that begins with "classdef".
classdef Base_ < matlab.System
    methods
        function obj = Base_(varargin), setProperties(obj, nargin, varargin{:}); end
        function c = clone(obj)
            c = feval(class(obj)); n = properties(obj); for k = 1:numel(n), c.(n{k}) = obj.(n{k}); end
        end
    end
end
classdef Element_ < phased.Base_
    methods
        function r = pattern(obj, fc, az, el, varargin)
            if nargin < 3, az = -180:180; end, if nargin < 4, el = -90:90; end
            r = arraypattern_(obj, fc, az, el, varargin, nargout == 0); if nargout == 0, clear r, end
        end
        function p = getElementPosition(obj), p = [0; 0; 0]; end
        function n = getNumElements(obj), n = 1; end
        function r = response_(obj, ang), r = step(obj, 1, ang); end
    end
end
classdef IsotropicAntennaElement < phased.Element_
    properties
        FrequencyRange = [0 1e20]
        BackBaffled = false
    end
    methods (Access = protected)
        function r = stepImpl(obj, fc, ang)
            u = azel2dir_(ang); r = ones(size(u, 2), 1); if obj.BackBaffled, r(u(1, :) < -1e-12) = 0; end
        end
    end
end
classdef CosineAntennaElement < phased.Element_
    properties
        FrequencyRange = [0 1e20]
        CosinePower = [1.5 1.5]
    end
    methods (Access = protected)
        function r = stepImpl(obj, fc, ang)
            azel2dir_(ang); if size(ang, 1) == 1, ang = [ang; 0 * ang]; end
            p = obj.CosinePower; if isscalar(p), p = [p p]; end
            r = (max(cosd(ang(1, :)), 0) .^ p(1) .* max(cosd(ang(2, :)), 0) .^ p(2)).';
        end
    end
end
classdef Array_ < phased.Base_
    properties
        Element = phased.IsotropicAntennaElement
        Taper = 1
    end
    methods
        function n = getNumElements(obj), n = size(getElementPosition(obj), 2); end
        function r = response_(obj, ang), r = response_(obj.Element, ang); end
        function t = getTaper(obj), t = obj.Taper(:); if isscalar(t), t = repmat(t, getNumElements(obj), 1); end, end
        function r = pattern(obj, fc, az, el, varargin)
            if nargin < 3, az = -180:180; end, if nargin < 4, el = -90:90; end
            r = arraypattern_(obj, fc, az, el, varargin, nargout == 0); if nargout == 0, clear r, end
        end
        function y = collectPlaneWave(obj, x, ang, fc, c)
            if nargin < 5, c = physconst('LightSpeed'); end, if nargin < 4, fc = 3e8; end
            y = x * steervec(getElementPosition(obj) * fc / c, ang).';
        end
        function viewArray(obj), p = getElementPosition(obj); plot3(p(1, :), p(2, :), p(3, :), 'o'), grid on, axis equal, xlabel('x (m)'), ylabel('y (m)'), zlabel('z (m)'), end
    end
    methods (Access = protected)
        function r = stepImpl(obj, fc, ang), r = repmat(response_(obj, ang).', getNumElements(obj), 1); end
    end
end
classdef ULA < phased.Array_
    properties
        NumElements = 2
        ElementSpacing = 0.5
        ArrayAxis = 'y'
    end
    methods
        function obj = ULA(varargin)
            n = {'NumElements', 'ElementSpacing'}; k = 1; while k <= min(nargin, 2) && isnumeric(varargin{k}), obj.(n{k}) = varargin{k}; k = k + 1; end
            setProperties(obj, nargin - k + 1, varargin{k:end});
        end
        function p = getElementPosition(obj)
            n = obj.NumElements; if ~isscalar(n) || ~(n >= 1) || n ~= round(n) || n > 1e5, error('phased:array:Size', 'NumElements must be a whole number.'); end
            p = zeros(3, n); p(strfind('xyz', lower(obj.ArrayAxis)), :) = ((0:n - 1) - (n - 1) / 2) * obj.ElementSpacing;
        end
    end
end
classdef URA < phased.Array_
    properties
        Size = [2 2]
        ElementSpacing = [0.5 0.5]
        ArrayNormal = 'x'
    end
    methods
        function obj = URA(varargin)
            n = {'Size', 'ElementSpacing'}; k = 1; while k <= min(nargin, 2) && isnumeric(varargin{k}), obj.(n{k}) = varargin{k}; k = k + 1; end
            setProperties(obj, nargin - k + 1, varargin{k:end});
        end
        function p = getElementPosition(obj)
            % Down each column, then along the row.
            s = obj.Size .* [1 1]; d = obj.ElementSpacing .* [1 1]; [i, j] = ndgrid(0:s(1) - 1, 0:s(2) - 1);
            v = ((s(1) - 1) / 2 - i(:).') * d(1); u = (j(:).' - (s(2) - 1) / 2) * d(2); o = 0 * u;
            switch lower(obj.ArrayNormal), case 'x', p = [o; u; v]; case 'y', p = [u; o; v]; case 'z', p = [u; v; o]; otherwise, error('phased:array:Normal', 'ArrayNormal must be ''x'', ''y'' or ''z''.'); end
        end
    end
end
classdef UCA < phased.Array_
    properties
        NumElements = 5
        Radius = 0.5
        ArrayNormal = 'z'
    end
    methods
        function obj = UCA(varargin)
            n = {'NumElements', 'Radius'}; k = 1; while k <= min(nargin, 2) && isnumeric(varargin{k}), obj.(n{k}) = varargin{k}; k = k + 1; end
            setProperties(obj, nargin - k + 1, varargin{k:end});
        end
        function p = getElementPosition(obj)
            a = ((0:obj.NumElements - 1) - (obj.NumElements - 1) / 2) * 360 / obj.NumElements; u = obj.Radius * cosd(a); v = obj.Radius * sind(a); o = 0 * u;
            switch lower(obj.ArrayNormal), case 'x', p = [o; u; v]; case 'y', p = [u; o; v]; case 'z', p = [u; v; o]; otherwise, error('phased:array:Normal', 'ArrayNormal must be ''x'', ''y'' or ''z''.'); end
        end
    end
end
classdef SteeringVector < phased.Base_
    properties
        SensorArray = phased.ULA
        PropagationSpeed = 299792458
        IncludeElementResponse = false
        NumPhaseShifterBits = 0
    end
    methods (Access = protected)
        function s = stepImpl(obj, fc, ang)
            s = steervec(getElementPosition(obj.SensorArray) * fc / obj.PropagationSpeed, ang, obj.NumPhaseShifterBits);
            if obj.IncludeElementResponse, s = s .* response_(obj.SensorArray, ang).'; end
        end
    end
end
classdef Waveform_ < phased.Base_
    % A pulse at the start of each repetition interval. Several PRFs are used in turn.
    properties
        SampleRate = 1e6
        PRF = 1e4
        PulseWidth = 5e-5
        OutputFormat = 'Pulses'
        NumPulses = 1
        NumSamples = 100
    end
    properties (Access = private)
        At = 0
    end
    methods
        function c = getMatchedFilter(obj), c = conj(flip(pulse_(obj))); end
        function r = dutycycle(obj), r = obj.PulseWidth * obj.PRF; end
        function plot(obj), x = interval_(obj, 1); plot((0:numel(x) - 1) / obj.SampleRate, real(x)), grid on, xlabel('Time (s)'), ylabel('Amplitude'), end
        function [m, d, f] = ambiguity_(obj), [m, d, f] = ambgfun(pulse_(obj), obj.SampleRate, obj.PRF); end
    end
    methods (Access = protected)
        function x = interval_(obj, k)
            if ~isvector(obj.PRF) || any(~(obj.PRF > 0)), error('phased:Waveform:PRF', 'The pulse repetition frequency must be positive.'); end
            n = obj.SampleRate / obj.PRF(mod(k - 1, numel(obj.PRF)) + 1); p = pulse_(obj);
            if abs(n - round(n)) > 1e-6 * n, error('phased:Waveform:PRF', 'The sample rate must be a multiple of the pulse repetition frequency.'); end
            if numel(p) > round(n), error('phased:Waveform:Width', 'The pulse is longer than the time between pulses.'); end
            x = zeros(round(n), 1); x(1:numel(p)) = p;
        end
        function resetImpl(obj), obj.At = 0; end
        function y = stepImpl(obj)
            m = numel(obj.PRF); x = [];
            if strcmpi(obj.OutputFormat, 'Pulses'), for k = 1:obj.NumPulses, x = [x; interval_(obj, obj.At + k)]; end, y = complex(x); obj.At = mod(obj.At + obj.NumPulses, m);
            elseif strcmpi(obj.OutputFormat, 'Samples'), for k = 1:m, x = [x; interval_(obj, k)]; end, n = obj.NumSamples; y = complex(x(mod(obj.At + (0:n - 1), numel(x)) + 1)); obj.At = mod(obj.At + n, numel(x));
            else, error('phased:Waveform:Format', 'OutputFormat must be ''Pulses'' or ''Samples''.');
            end
        end
    end
end
classdef RectangularWaveform < phased.Waveform_
    methods
        function p = pulse_(obj), p = ones(round(obj.PulseWidth * obj.SampleRate), 1); end
        function b = bandwidth(obj), b = 1 / obj.PulseWidth; end
    end
end
classdef LinearFMWaveform < phased.Waveform_
    properties
        SweepBandwidth = 1e5
        SweepDirection = 'Up'
        SweepInterval = 'Positive'
        Envelope = 'Rectangular'
    end
    methods
        function p = pulse_(obj)
            t = (0:round(obj.PulseWidth * obj.SampleRate) - 1).' / obj.SampleRate; p = sweep_(t, obj.PulseWidth, obj.SweepBandwidth, obj.SweepDirection, obj.SweepInterval);
            if strcmpi(obj.Envelope, 'Gaussian'), p = p .* exp(-((t / obj.PulseWidth - 0.5) * 2) .^ 2 * log(1e3) / 2); elseif ~strcmpi(obj.Envelope, 'Rectangular'), error('phased:Waveform:Envelope', 'Envelope must be ''Rectangular'' or ''Gaussian''.'); end
        end
        function b = bandwidth(obj), b = obj.SweepBandwidth; end
        function s = getSweepSlope(obj), s = obj.SweepBandwidth / obj.PulseWidth; end
        function c = getStretchProcessor(obj, r0, span)
            c = phased.StretchProcessor('SampleRate', obj.SampleRate, 'PulseWidth', obj.PulseWidth, 'PRF', obj.PRF, 'SweepSlope', getSweepSlope(obj), 'SweepInterval', obj.SweepInterval, 'ReferenceRange', r0, 'RangeSpan', span);
        end
    end
end
classdef PhaseCodedWaveform < phased.Waveform_
    properties
        Code = 'Frank'
        ChipWidth = 1e-5
        NumChips = 4
        SequenceIndex = 1
    end
    methods
        function p = pulse_(obj)
            m = obj.ChipWidth * obj.SampleRate; if abs(m - round(m)) > 1e-6 || m < 1, error('phased:Waveform:Chip', 'A chip must last a whole number of samples.'); end
            p = repelem(chips_(obj.Code, obj.NumChips, obj.SequenceIndex), round(m), 1);
        end
        function b = bandwidth(obj), b = 1 / obj.ChipWidth; end
        function r = dutycycle(obj), r = obj.ChipWidth * obj.NumChips * obj.PRF; end
    end
end
classdef FMCWWaveform < phased.Base_
    properties
        SampleRate = 1e6
        SweepTime = 1e-4
        SweepBandwidth = 1e5
        SweepDirection = 'Up'
        SweepInterval = 'Positive'
        NumSweeps = 1
    end
    methods
        function b = bandwidth(obj), b = obj.SweepBandwidth; end
    end
    methods (Access = protected)
        function y = stepImpl(obj)
            t = (0:round(obj.SweepTime * obj.SampleRate) - 1).' / obj.SampleRate; f = @(d) sweep_(t, obj.SweepTime, obj.SweepBandwidth, d, obj.SweepInterval);
            if strcmpi(obj.SweepDirection, 'Triangle'), x = {f('Up'), f('Down')}; else, x = {f(obj.SweepDirection)}; end
            y = complex(vertcat(x{mod(0:obj.NumSweeps - 1, numel(x)) + 1}));
        end
    end
end
classdef Transmitter < phased.Base_
    properties
        PeakPower = 5000
        Gain = 20
        LossFactor = 0
        InUseOutputPort = false
    end
    methods (Access = protected)
        function [y, on] = stepImpl(obj, x), y = x * sqrt(obj.PeakPower * 10 ^ ((obj.Gain - obj.LossFactor) / 10)); on = any(x ~= 0, 2); end
    end
end
classdef Radiator < phased.Base_
    properties
        Sensor = phased.IsotropicAntennaElement
        PropagationSpeed = 299792458
        OperatingFrequency = 3e8
        CombineRadiatedSignals = true
        WeightsInputPort = false
    end
    methods (Access = protected)
        function y = stepImpl(obj, x, ang, w)
            n = getNumElements(obj.Sensor); if size(x, 2) == 1, x = repmat(x, 1, n); end
            if size(x, 2) ~= n, error('phased:Radiator:Size', 'The signal must have one column, or one for each element.'); end
            if nargin > 3, x = x .* w(:).'; end
            r = response_(obj.Sensor, ang).'; if obj.CombineRadiatedSignals, y = x * (steervec(getElementPosition(obj.Sensor) * obj.OperatingFrequency / obj.PropagationSpeed, ang) .* r); else, y = x .* r; end
        end
    end
end
classdef Collector < phased.Base_
    properties
        Sensor = phased.IsotropicAntennaElement
        PropagationSpeed = 299792458
        OperatingFrequency = 3e8
        WeightsInputPort = false
    end
    methods (Access = protected)
        function y = stepImpl(obj, x, ang, w)
            s = steervec(getElementPosition(obj.Sensor) * obj.OperatingFrequency / obj.PropagationSpeed, ang) .* response_(obj.Sensor, ang).';
            if size(x, 2) ~= size(s, 2), error('phased:Collector:Size', 'The signal needs a column for each angle.'); end
            y = x * s.'; if nargin > 3, y = y .* w(:).'; end
        end
    end
end
classdef FreeSpace < phased.Base_
    properties
        PropagationSpeed = 299792458
        OperatingFrequency = 3e8
        TwoWayPropagation = false
        SampleRate = 1e6
    end
    properties (Access = private)
        Tail
    end
    methods (Access = protected)
        function resetImpl(obj), obj.Tail = []; end
        function y = stepImpl(obj, x, p1, p2, v1, v2)
            [r, v] = path_(p1, p2, v1, v2, size(x, 2)); [y, obj.Tail] = delayline_(obj.Tail, x, r, v, 0 * r + 1, obj, 1 + obj.TwoWayPropagation);
        end
    end
end
classdef TwoRayChannel < phased.Base_
    % The ground is the plane z = 0; both rays are added.
    properties
        PropagationSpeed = 299792458
        OperatingFrequency = 3e8
        SampleRate = 1e6
        GroundReflectionCoefficient = -1
    end
    properties (Access = private)
        Tail
    end
    methods (Access = protected)
        function resetImpl(obj), obj.Tail = []; end
        function y = stepImpl(obj, x, p1, p2, v1, v2)
            if any([p1(3, :) p2(3, :)] < 0), error('phased:TwoRayChannel:Height', 'Both ends must be above the ground.'); end
            m = size(x, 2); [r, v] = path_(p1, p2, v1, v2, m); [ri, vi] = path_(p1 .* [1; 1; -1], p2, v1 .* [1; 1; -1], v2, m);
            [y, obj.Tail] = delayline_(obj.Tail, [x x], [r ri], [v vi], [0 * r + 1, 0 * r + obj.GroundReflectionCoefficient], obj, 1); y = y(:, 1:m) + y(:, m + 1:end);
        end
    end
end
classdef RadarTarget < phased.Base_
    properties
        MeanRCS = 1
        MeanRCSSource = 'Property'
        Model = 'Nonfluctuating'
        PropagationSpeed = 299792458
        OperatingFrequency = 3e8
        SeedSource = 'Auto'
        Seed = 0
    end
    properties (Access = private)
        Now = []
        Own = 0
    end
    methods (Access = protected)
        function resetImpl(obj), obj.Now = []; obj.Own = obj.Seed; end
        function y = stepImpl(obj, x, varargin)
            m = size(x, 2); a = varargin; s = obj.MeanRCS;
            if strcmpi(obj.MeanRCSSource, 'Input port'), s = a{1}; a(1) = []; end
            s = s(:).' .* ones(1, m);
            if ~strcmpi(obj.Model, 'Nonfluctuating')
                if isempty(a), error('phased:RadarTarget:Update', 'A fluctuating target needs an input that says when its cross section changes.'); end
                if a{1} || isempty(obj.Now)
                    if any(strcmpi(obj.Model, {'Swerling1', 'Swerling2'})), k = 1; elseif any(strcmpi(obj.Model, {'Swerling3', 'Swerling4'})), k = 2; else, error('phased:RadarTarget:Model', 'The model must be ''Nonfluctuating'' or ''Swerling1'' to ''Swerling4''.'); end
                    if strcmpi(obj.SeedSource, 'Property'), [u, obj.Own] = seeded_(obj.Own, k, m); else, u = rand(k, m); end
                    obj.Now = -sum(log(u), 1) / k;
                end
                s = s .* obj.Now;
            end
            y = x .* sqrt(4 * pi * s) * obj.OperatingFrequency / obj.PropagationSpeed;
        end
    end
end
classdef Platform < phased.Base_
    properties
        InitialPosition = [0; 0; 0]
        Velocity = [0; 0; 0]
        MotionModel = 'Velocity'
        InitialVelocity = [0; 0; 0]
        Acceleration = [0; 0; 0]
    end
    properties (Access = private)
        X
        V
    end
    methods
        function obj = Platform(varargin)
            n = {'InitialPosition', 'Velocity'}; k = 1; while k <= min(nargin, 2) && isnumeric(varargin{k}), obj.(n{k}) = varargin{k}; k = k + 1; end
            setProperties(obj, nargin - k + 1, varargin{k:end});
        end
    end
    methods (Access = protected)
        function resetImpl(obj)
            obj.X = obj.InitialPosition; if strcmpi(obj.MotionModel, 'Velocity'), obj.V = obj.Velocity; elseif strcmpi(obj.MotionModel, 'Acceleration'), obj.V = obj.InitialVelocity; else, error('phased:Platform:Model', 'MotionModel must be ''Velocity'' or ''Acceleration''.'); end
            if size(obj.X, 1) ~= 3 || size(obj.V, 1) ~= 3, error('phased:Platform:Size', 'Positions and velocities must have three rows.'); end
        end
        function [p, v] = stepImpl(obj, t)
            p = obj.X; v = obj.V; a = zeros(3, 1); if strcmpi(obj.MotionModel, 'Acceleration'), a = obj.Acceleration; end
            obj.X = p + v * t + a * t ^ 2 / 2; obj.V = v + a * t;
        end
    end
end
classdef ReceiverPreamp < phased.Base_
    properties
        Gain = 20
        LossFactor = 0
        NoiseMethod = 'Noise temperature'
        NoiseFigure = 0
        ReferenceTemperature = 290
        SampleRate = 1e6
        NoisePower = 1
        EnableInputPort = false
        SeedSource = 'Auto'
        Seed = 0
    end
    properties (Access = private)
        Own = 0
    end
    methods (Access = protected)
        function resetImpl(obj), obj.Own = obj.Seed; end
        function y = stepImpl(obj, x, on)
            if strcmpi(obj.NoiseMethod, 'Noise power'), n = obj.NoisePower; else, n = noisepow(obj.SampleRate, obj.NoiseFigure, obj.ReferenceTemperature); end
            if strcmpi(obj.SeedSource, 'Property'), [u, obj.Own] = seeded_(obj.Own, 2 * size(x, 1), size(x, 2)); k = size(x, 1); w = sqrt(-log(u(1:k, :))) .* exp(2i * pi * u(k + 1:end, :));
            else, w = (randn(size(x)) + 1i * randn(size(x))) / sqrt(2);
            end
            y = 10 ^ ((obj.Gain - obj.LossFactor) / 20) * (x + sqrt(n) * w);
            if nargin > 2, y = y .* (on(:) ~= 0); end
        end
    end
end
classdef MatchedFilter < phased.Base_
    properties
        Coefficients = [1; 1]
        SpectrumWindow = 'None'
        GainOutputPort = false
    end
    methods (Access = protected)
        function [y, g] = stepImpl(obj, x, c)
            if nargin < 3, c = obj.Coefficients; end
            if ~strcmpi(obj.SpectrumWindow, 'None'), error('phased:MatchedFilter:Window', 'Spectrum windows are not supported. Weight the coefficients instead.'); end
            y = complex(filter(c(:), 1, x)); g = 10 * log10(sum(abs(c(:)) .^ 2));
        end
    end
end
classdef TimeVaryingGain < phased.Base_
    properties
        RangeLoss = 0
        ReferenceLoss = 0
    end
    methods (Access = protected)
        function y = stepImpl(obj, x), y = x .* 10 .^ ((obj.RangeLoss(:) - obj.ReferenceLoss) / 20); end
    end
end
classdef StretchProcessor < phased.Base_
    properties
        SampleRate = 1e6
        PulseWidth = 5e-5
        PRF = 1e4
        SweepSlope = 2e9
        SweepInterval = 'Positive'
        PropagationSpeed = 299792458
        ReferenceRange = 5000
        RangeSpan = 500
    end
    methods (Access = protected)
        function y = stepImpl(obj, x)
            % The reference sweep starts with the echo of the reference range and lasts for the whole span.
            t = (0:size(x, 1) - 1).' / obj.SampleRate - 2 * obj.ReferenceRange / obj.PropagationSpeed; h = obj.RangeSpan / obj.PropagationSpeed; b = obj.SweepSlope * obj.PulseWidth;
            o = 0; if strcmpi(obj.SweepInterval, 'Symmetric'), o = b / 2; end
            y = x .* exp(-2i * pi * (obj.SweepSlope * t .^ 2 / 2 - o * t)) .* (t >= -h & t < obj.PulseWidth + h);
        end
    end
end
classdef CFARDetector < phased.Base_
    properties
        Method = 'CA'
        Rank = 1
        NumGuardCells = 2
        NumTrainingCells = 2
        ThresholdFactor = 'Auto'
        ProbabilityFalseAlarm = 0.1
        CustomThresholdFactor = 1
        ThresholdOutputPort = false
        NoisePowerOutputPort = false
    end
    methods (Access = protected)
        function varargout = stepImpl(obj, x, cut, k)
            if nargin < 3, cut = 1:size(x, 1); end
            g = obj.NumGuardCells / 2; h = obj.NumTrainingCells / 2; n = size(x, 1); if any([g h] ~= round([g h])) || h < 1, error('phased:CFAR:Cells', 'The numbers of guard and training cells must be even.'); end
            if n < 2 * h + g + 1, error('phased:CFAR:Size', 'The signal is shorter than the training window.'); end
            a = 0; if nargin > 3, a = k; end
            cut = cut(:).'; c = size(x, 2); m = numel(cut); p = zeros(m, c); in = cut > g + h & cut <= n - g - h; q = nnz(in);
            pick = @(k) reshape(x(k(:), :), h, []); if q, p(in, :) = reshape(cfarlevel_(obj, pick((-g - h:-g - 1).' + cut(in)), pick((g + 1:g + h).' + cut(in))), q, c); end
            for i = find(~in)
                % Near the ends, more cells of the other side keep their number.
                k = cut(i); l = k - g - 1:-1:max(k - g - h, 1); r = k + g + 1:min(k + g + h, n);
                if numel(l) < h, r = k + g + 1:min(k + g + 2 * h - numel(l), n); elseif numel(r) < h, l = k - g - 1:-1:max(k - g - 2 * h + numel(r), 1); end
                p(i, :) = cfarlevel_(obj, x(l, :), x(r, :));
            end
            t = cfarscale_(obj, 2 * h, a) * p; y = x(cut, :) > t;
            varargout = {y}; if obj.ThresholdOutputPort, varargout{end + 1} = t; end, if obj.NoisePowerOutputPort, varargout{end + 1} = p; end
        end
    end
end
classdef CFARDetector2D < phased.Base_
    properties
        Method = 'CA'
        Rank = 1
        GuardBandSize = 1
        TrainingBandSize = 1
        ThresholdFactor = 'Auto'
        ProbabilityFalseAlarm = 0.1
        CustomThresholdFactor = 1
        ThresholdOutputPort = false
        NoisePowerOutputPort = false
    end
    methods (Access = protected)
        function varargout = stepImpl(obj, x, cut, k)
            g = obj.GuardBandSize .* [1 1]; b = g + obj.TrainingBandSize .* [1 1]; [i, j] = ndgrid(-b(1):b(1), -b(2):b(2)); ring = abs(i) > g(1) | abs(j) > g(2);
            if size(cut, 1) ~= 2 || any(cut(1, :) <= b(1) | cut(1, :) > size(x, 1) - b(1) | cut(2, :) <= b(2) | cut(2, :) > size(x, 2) - b(2)), error('phased:CFAR:Size', 'The training window around a cell must lie inside of the image.'); end
            % A half is left, or above in the same column.
            before = ring & (j < 0 | j == 0 & i < 0); after = ring & ~before; a = 0; if nargin > 3, a = k; end
            o = i + j * size(x, 1); at = cut(1, :) + (cut(2, :) - 1) * size(x, 1); pick = @(o) reshape(x(o(:) + at), numel(o), []);
            p = cfarlevel_(obj, pick(o(before)), pick(o(after))).'; t = cfarscale_(obj, nnz(ring), a) * p; y = reshape(x(at), [], 1) > t;
            varargout = {y}; if obj.ThresholdOutputPort, varargout{end + 1} = t; end, if obj.NoisePowerOutputPort, varargout{end + 1} = p; end
        end
    end
end
classdef RangeDopplerResponse < phased.Base_
    properties
        RangeMethod = 'Matched filter'
        SampleRate = 1e6
        PropagationSpeed = 299792458
        SweepSlope = 1e9
        DechirpInput = false
        DopplerFFTLengthSource = 'Auto'
        DopplerFFTLength = 1024
        DopplerOutput = 'Frequency'
        OperatingFrequency = 3e8
        PRFSource = 'Auto'
        PRF = 1e4
    end
    methods
        function plotResponse(obj, varargin)
            [r, y, x] = step(obj, varargin{:}); imagesc(x, y, 20 * log10(abs(r) + eps)), axis xy, colorbar, ylabel('Range (m)'); if strcmpi(obj.DopplerOutput, 'Speed'), xlabel('Speed (m/s)'), else, xlabel('Doppler frequency (Hz)'), end
        end
    end
    methods (Access = protected)
        function [r, rng, dop] = stepImpl(obj, x, c)
            if ndims(x) > 2, error('phased:RangeDoppler:Size', 'The signal must be a matrix of samples by pulses.'); end
            [n, m] = size(x); c0 = obj.PropagationSpeed;
            switch lower(obj.RangeMethod)
                case 'matched filter'
                    % The filter's delay is taken out, so that the first row is range zero.
                    if nargin < 3, error('phased:RangeDoppler:Coefficients', 'The matched filter needs its coefficients.'); end
                    k = numel(c); r = filter(c(:), 1, [x; zeros(k - 1, m)]); r = r(k:end, :); rng = c0 / 2 * (0:n - 1).' / obj.SampleRate;
                case 'fft'
                    if obj.DechirpInput, if nargin < 3, error('phased:RangeDoppler:Reference', 'Dechirping needs the reference signal.'); end, x = dechirp(x, c); end
                    r = fftshift(fft(x), 1); rng = (ceil(-n / 2):ceil(n / 2) - 1).' / n * obj.SampleRate * c0 / (2 * obj.SweepSlope);
                otherwise, error('phased:RangeDoppler:Method', 'RangeMethod must be ''Matched filter'' or ''FFT''.');
            end
            f = obj.SampleRate / n; if strcmpi(obj.PRFSource, 'Property'), f = obj.PRF; end
            l = m; if strcmpi(obj.DopplerFFTLengthSource, 'Property'), l = obj.DopplerFFTLength; end
            r = fftshift(fft(r, l, 2), 2); dop = (ceil(-l / 2):ceil(l / 2) - 1).' / l * f; if strcmpi(obj.DopplerOutput, 'Speed'), dop = dop * c0 / obj.OperatingFrequency / 2; end
        end
    end
end
classdef Beam_ < phased.Base_
    properties
        SensorArray = phased.ULA
        PropagationSpeed = 299792458
        OperatingFrequency = 3e8
        DirectionSource = 'Property'
        Direction = [0; 0]
        WeightsOutputPort = false
    end
    methods (Access = protected)
        function s = steer_(obj, ang), s = steervec(getElementPosition(obj.SensorArray) * obj.OperatingFrequency / obj.PropagationSpeed, ang); end
    end
end
classdef PhaseShiftBeamformer < phased.Beam_
    properties
        WeightsNormalization = 'Distortionless'
    end
    methods (Access = protected)
        function [y, w] = stepImpl(obj, x, ang)
            if nargin < 3, ang = obj.Direction; end
            w = steer_(obj, ang); if strcmpi(obj.WeightsNormalization, 'Distortionless'), w = w / size(w, 1); else, w = w / sqrt(size(w, 1)); end
            y = x * conj(w);
        end
    end
end
classdef MVDRBeamformer < phased.Beam_
    properties
        DiagonalLoadingFactor = 0
        TrainingInputPort = false
    end
    methods (Access = protected)
        function [y, w] = stepImpl(obj, x, varargin)
            a = varargin; t = x; if obj.TrainingInputPort, t = a{1}; a(1) = []; end
            ang = obj.Direction; if ~isempty(a), ang = a{1}; end
            r = snapcov_(t) + obj.DiagonalLoadingFactor * eye(size(x, 2)); s = steer_(obj, ang);
            if rcond(r) < 1e-15, error('phased:MVDRBeamformer:Singular', 'The covariance of the signals is singular. Give more samples than elements, or a diagonal loading factor.'); end
            w = r \ s; w = w ./ sum(conj(s) .* w, 1); y = x * conj(w);
        end
    end
end
classdef Scan_ < phased.Beam_
    properties
        ScanAngles = -90:90
        DOAOutputPort = false
        NumSignals = 1
        ForwardBackwardAveraging = false
    end
    methods
        function plotSpectrum(obj, x), p = step(obj, x); plot(obj.ScanAngles(1, :), 20 * log10(p / max(p))), grid on, xlabel('Azimuth (degrees)'), ylabel('Power (dB)'), end
    end
    methods (Access = protected)
        function [y, a] = stepImpl(obj, x)
            r = snapcov_(x); if obj.ForwardBackwardAveraging, r = (r + rot90(conj(r), 2)) / 2; end
            y = sqrt(spectrum_(obj, r, steer_(obj, obj.ScanAngles))); g = obj.ScanAngles; if size(g, 1) == 1, g = [g; 0 * g]; end
            a = peakangles_(y, g, obj.NumSignals); if size(obj.ScanAngles, 1) == 1, a = a(1, :); end
        end
    end
end
classdef BeamscanEstimator < phased.Scan_
    methods (Access = protected)
        function p = spectrum_(obj, r, s), p = max(real(sum(conj(s) .* (r * s), 1)), 0).' / size(s, 1) ^ 2; end
    end
end
classdef MVDREstimator < phased.Scan_
    methods (Access = protected)
        function p = spectrum_(obj, r, s), p = 1 ./ max(real(sum(conj(s) .* (r \ s), 1)), realmin).'; end
    end
end
classdef MUSICEstimator < phased.Scan_
    methods (Access = protected)
        function p = spectrum_(obj, r, s), p = musicspec_(r, obj.NumSignals, s); end
    end
end
classdef SumDifferenceMonopulseTracker < phased.Beam_
    % For linear arrays: the phase between two halves gives the direction near the steering angle.
    methods (Access = protected)
        function a = stepImpl(obj, x, ang)
            if ~isa(obj.SensorArray, 'phased.ULA') || getNumElements(obj.SensorArray) < 2, error('phased:Monopulse:Array', 'This tracker needs a phased.ULA with at least two elements.'); end
            p = getElementPosition(obj.SensorArray); n = size(p, 2); h = floor(n / 2); l = obj.PropagationSpeed / obj.OperatingFrequency; y = x .* steer_(obj, ang(1))'; s = sum(sum(y(:, n - h + 1:n), 2) .* conj(sum(y(:, 1:h), 2)));
            a = asind(max(min(sind(ang(1)) + angle(s) * l / (2 * pi * (n - h) * obj.SensorArray.ElementSpacing), 1), -1));
        end
    end
end
