% Every kind of block against values worked out by hand or closed-form solutions.

% --- math ---
near(at0('Polyval', {[1 2]}, 'Coefs', '[1 2 3]'), [6 11]);
near(at0('Bias', {[1 2]}, 'Bias', '[3 4]'), [4 6]);
near(at0('Sqrt', {-4}, 'Operator', 'signedSqrt'), -2); near(at0('Sqrt', {4}, 'Operator', 'rSqrt'), 0.5);
near(at0('Trigonometry', {pi/6}, 'Operator', 'sincos'), [0.5 sqrt(3)/2]);
near(at0('Trigonometry', {1, 2}, 'Operator', 'atan2'), atan2(1, 2));
near(at0('Math', {[1 2;3 4]}, 'Operator', 'transpose'), [1 2 3 4]);
near(at0('Product', {[1 2;3 4], [1;1]}, 'Inputs', '**', 'Multiplication', 'Matrix(*)'), [3 7]);
near(at0('Product', {[2 0;0 4]}, 'Inputs', '/', 'Multiplication', 'Matrix(*)'), [0.5 0 0 0.25]);
near(at0('Product', {[2 3 4]}, 'Inputs', '*'), 24); near(at0('Sum', {[2 3 4]}, 'Inputs', '-'), -9);
near(at0('Sum', {[1 2;3 4]}, 'Inputs', '+', 'CollapseMode', 'Specified dimension', 'CollapseDim', '2'), [3 7]);
near(at0('Gain', {[1;2]}, 'Gain', '[1 2;3 4]', 'Multiplication', 'Matrix(K*u)'), [5 11]);
near(at0('Gain', {[1 2;3 4]}, 'Gain', '[1;1]', 'Multiplication', 'Matrix(u*K)'), [3 7]);
near(at0('SumOfElements', {[1 2;3 4]}), 10); near(at0('UnaryMinus', {[1 -2]}), [-1 2]);
near(at0('SliderGain', {3}, 'gain', '1.5'), 4.5);
near(at0('Reshape', {1:4}, 'OutputDimensionality', 'Customize', 'OutputDimensions', '[2 2]'), 1:4);
near(at0('PermuteDimensions', {[1 2 3;4 5 6]}), [1 2 3 4 5 6]);
near(at0('Concatenate', {[1;2], [3;4]}), 1:4); near(at0('Vector Concatenate', {[1 2], 3}), 1:3);
near(at0('Concatenate', {[1 2;5 6], [3 4;7 8]}, 'ConcatenateDimension', '1'), [1 5 3 7 2 6 4 8]);
near(at0('Find', {[0 5 0 7]}), [2 4 0 0]); near(at0('Find', {[0 5 7]}, 'IndexMode', 'Zero-based', 'ShowOutputForNonzeroInputValues', 'on'), [1 2 0 5 7 0]);
near(at0('Assignment', {[1 2 3], 9}, 'Indices', '2'), [1 9 3]);
near(at0('Assignment', {zeros(2,3), [7;8]}, 'NumberOfDimensions', '2', 'IndexOptions', 'Select all,Index vector (dialog)', 'Indices', '1,3'), [0 0 0 0 7 8]);
near(at0('Selector', {[5 6 7]}, 'Indices', '[3 1]'), [7 5]);
near(at0('Selector', {[5 6 7], 1}, 'IndexMode', 'Zero-based', 'IndexOptions', 'Index vector (port)'), 6);
near(at0('Selector', {[1 2 3;4 5 6]}, 'NumberOfDimensions', '2', 'IndexOptions', 'Select all,Index vector (dialog)', 'Indices', '1,[3 1]'), [3 6 1 4]);
near(at0('ComplexToRealImag', {3+4i}), [3 4]); near(at0('ComplexToMagnitudeAngle', {3+4i}), [5 atan2(4, 3)]);
near(at0('Abs', {[3+4i 0]}), [5 0]);
o = chain({'RealImagToComplex', 'Gain', 'ComplexToRealImag'}, {1, 2}, {{}, {'Gain', '1i'}, {}}); near(o, [-2 1]);
o = chain({'MagnitudeAngleToComplex', 'Math', 'ComplexToMagnitudeAngle'}, {2, 0.5}, {{}, {'Operator', 'square'}, {}}); near(o, [4 1]);
near(at0('Width', {zeros(3, 2)}), 6);

% --- logic and bits ---
near(at0('IntervalTest', {[-0.5 0 0.6]}), [1 1 0]); near(at0('IntervalTest', {[-0.5 0.5]}, 'IntervalClosedLeft', 'off'), [0 1]);
near(at0('IntervalTestDynamic', {3, [1 2 4], 1}), [1 1 0]);
near(at0('CombinatorialLogic', {[1 0 1]}), [1 0]);
near(at0('CompareToConstant', {[2 3 4]}, 'relop', '>', 'const', '3'), [0 0 1]);
near(at0('BitwiseOperator', {uint8(170)}, 'logicop', 'AND', 'BitMask', '15'), 10);
near(at0('BitwiseOperator', {uint8(12), uint8(10)}, 'logicop', 'XOR', 'UseBitMask', 'off', 'NumInputPorts', '2'), 6);
near(at0('BitwiseOperator', {uint8(12)}, 'logicop', 'NOT'), 243);
near(at0('BitSet', {uint8(1)}, 'iBit', '3'), 9); near(at0('BitClear', {uint8(15)}, 'iBit', '1'), 13);
near(at0('ArithShift', {uint8(3)}, 'BitShiftNumber', '2'), 12); near(at0('ArithShift', {uint8(200)}, 'BitShiftDirection', 'Right', 'BitShiftNumber', '3'), 25);
near(sampled('DetectChange', [0 0 1 1 2]'), [0 0 1 0 1]'); near(sampled('DetectIncrease', [0 1 0 2]'), [0 1 0 1]');
near(sampled('DetectDecrease', [0 1 0 2]'), [0 0 1 0]'); near(sampled('DetectRisePositive', [0 1 2 -1 3]'), [0 1 0 0 1]');
near(sampled('DetectFallNegative', [0 -1 -2 1 -3]'), [0 1 0 0 1]');

% --- types ---
near(at0('DataTypeConversion', {[-3.7 300 2.5]}, 'OutDataTypeStr', 'uint8', 'SaturateOnIntegerOverflow', 'on'), [0 255 2]);
near(at0('DataTypeConversion', {300.7}, 'OutDataTypeStr', 'uint8'), 44); near(at0('DataTypeConversion', {[2.5 3.5]}, 'OutDataTypeStr', 'int16', 'RndMeth', 'Convergent'), [2 4]);
near(at0('Gain', {int8(100)}, 'Gain', '2', 'OutDataTypeStr', 'int8', 'SaturateOnIntegerOverflow', 'on'), 127);
o = outof('Gain', {single(0.1)}, 'Gain', '3'); assert(isa(o, 'single') && o(end) == single(0.1) * 3);
o = outof('RelationalOperator', {1, 2}); assert(islogical(o));

% --- limits ---
near(at0('SaturationDynamic', {2, [0 1.5 3], 1}), [1 1.5 2]); near(at0('DeadZoneDynamic', {2, [0 1.5 3], 1}), [-1 0 1]);
near(at0('WrapToZero', {[3 6]}, 'Threshold', '5'), [3 0]); near(at0('Quantizer', {[0.24 0.26 -0.8]}), [0 0.5 -1]);
near(at0('Coulomb', {[2 0 -2]}, 'offset', '3', 'gain', '0.5'), [4 0 -4]);
near(sampled('Backlash', [0 1 2 1.5 0.5]'), [0 0.5 1.5 1.5 1]');
near(sampled('Relay', [0 2 0.5 -2 0.5]', 'OnSwitchValue', '1', 'OffSwitchValue', '-1'), [0 1 1 0 0]');
near(sampled('RateLimiterDynamic', [1 0 -2; 1 5 -2; 1 5 -2; 1 -9 -2]), [0 1 2 0]');

% --- lookup ---
near(at0('Lookup_n-D', {[-1 0.5 3]}, 'Table', '[0 1 4]', 'BreakpointsForDimension1', '[0 1 2]'), [-1 0.5 7]);
near(at0('Lookup_n-D', {[-1 0.5 3]}, 'Table', '[0 1 4]', 'BreakpointsForDimension1', '[0 1 2]', 'ExtrapMethod', 'Clip'), [0 0.5 4]);
near(at0('Lookup_n-D', {[0.4 0.6 1.5]}, 'Table', '[0 1 4]', 'BreakpointsForDimension1', '[0 1 2]', 'InterpMethod', 'Nearest'), [0 1 4]);
near(at0('Lookup_n-D', {[0.4 0.6 1.5]}, 'Table', '[0 1 4]', 'BreakpointsForDimension1', '[0 1 2]', 'InterpMethod', 'Flat'), [0 0 1]);
x = 0:0.5:3; q = [0.2 1.7 2.9]; % a cubic is its own spline
near(at0('Lookup_n-D', {q}, 'Table', '(0:0.5:3).^3', 'BreakpointsForDimension1', '0:0.5:3', 'InterpMethod', 'Cubic spline'), q.^3, 1e-12);
near(at0('Lookup_n-D', {q}, 'Table', 'sin(0:0.5:3)', 'BreakpointsForDimension1', '0:0.5:3', 'InterpMethod', 'Cubic spline'), interp1(x, sin(x), q, 'spline'), 1e-12);
near(at0('2-D Lookup Table', {16, 22}), 12); near(at0('2-D Lookup Table', {[10 31], [10 31]}), [4 23]);
near(at0('n-D Lookup Table', {22, 31, 6}), 20);
near(chain({'PreLookup', 'Interpolation_n-D'}, {[15 27]}, {{}, {'Table', '(1:11).^2'}}), [2.5 (4 + 0.7*5)]);
near(at0('LookupNDDirect', {1, 2}), 20); near(at0('LookupNDDirect', {1}, 'InputsSelectThisObjectFromTable', 'Column'), [5 19 18]);
near(at0('LookupTableDynamic', {1.5, [1 2 3], [10 20 40]}), 15); near(at0('SineLookup', {1/12}), 0.5); near(at0('CosineLookup', {1/6}), 0.5);

% --- discrete ---
u = [1 2 4 8 16]';
near(sampled('UnitDelay', u, 'InitialCondition', '7'), [7 1 2 4 8]'); near(sampled('Delay', u, 'DelayLength', '3', 'InitialCondition', '[5 6 7]'), [5 6 7 1 2]');
near(sampled('Variable Integer Delay', [u [0 1 1 2 5]']), [1 1 2 2 0]'); near(sampled('Resettable Delay', [u [0 0 1 1 0]']), [0 1 0 4 8]');
near(sampled('Difference', u), [1 1 2 4 8]'); near(sampled('DiscreteDerivative', u, 'gainval', '2'), [2 2 4 8 16]');
near(sampled('TappedDelay', u, 'NumDelays', '2'), [0 0; 0 1; 1 2; 2 4; 4 8]); near(sampled('TappedDelay', u, 'NumDelays', '2', 'DelayOrder', 'Newest', 'includeCurrent', 'on'), [1 0 0; 2 1 0; 4 2 1; 8 4 2; 16 8 4]);
near(sampled('DiscreteFilter', u, 'Numerator', '[1 2]', 'Denominator', '[1 0.5]'), filter([1 2], [1 0.5], u)); near(sampled('DiscreteFir', u, 'Coefficients', '[1 2 3]'), filter([1 2 3], 1, u));
near(sampled('DiscreteTransferFcn', u, 'Numerator', '[1]', 'Denominator', '[1 0.5]'), filter([0 1], [1 0.5], u));
near(sampled('DiscreteZeroPole', u, 'Zeros', '0.5', 'Poles', '[0 -0.5]', 'Gain', '2'), filter([0 2 -1], [1 0.5 0], u));
near(sampled('MinMaxRunningResettable', [3 0; 1 0; 5 0; 2 1; 0 0], 'Function', 'max', 'vinit', '-9'), [3 3 5 -9 0]' .* [1 1 1 0 1]' + [0 0 0 2 0]' + [0 0 0 0 2]');
near(sampled('SampleTimeMath', u, 'TsampMathOp', '*', 'weightValue', '3'), 3 * u);
near(sampled('DiscreteIntegrator', u, 'IntegratorMethod', 'Integration: Trapezoidal', 'gainval', '2'), 2 * ([0; cumsum(u(1:4))] + u/2));
near(sampled('InitialCondition', u, 'Value', '9'), [9; u(2:end)]);
near(sampled('CounterLimited', zeros(5, 0), 'uplimit', '2'), [0 1 2 0 1]'); near(sampled('CounterFreeRunning', zeros(6, 0), 'NumBits', '2'), [0 1 2 3 0 1]');
near(sampled('RepeatingSequenceStair', zeros(4, 0), 'OutValues', '[4 5 6]'), [4 5 6 4]');
% Discrete PID: the sums written out.
s = sampled('DiscretePIDController', u, 'P', '2', 'I', '3', 'D', '1', 'N', '0.5', 'SampleTime', '1');
i = 0; d = 0; w = zeros(5, 1); for k = 1:5, f = 0.5 * (u(k) - d); w(k) = 2*u(k) + i + f; i = i + 3*u(k); d = d + f; end, near(s, w);
s = sampled('DiscretePIDController', u, 'P', '1', 'I', '1', 'SampleTime', '1', 'LimitOutput', 'on', 'UpperSaturationLimit', '10', 'AntiWindupMode', 'clamping');
near(s, [1 3 7 10 10]');

% --- continuous ---
near(final('SecondOrderIntegrator', 2, 3, 'ICX', '1', 'ICDXDT', '-1'), [1 - 3 + 9, -1 + 6], 1e-8);
near(final('SecondOrderIntegrator', 1, 3, 'LimitX', 'on', 'UpperLimitX', '2'), [2 0], 1e-8);
% The 2-DOF controller with b = c = 0 acts on the measurement.
near(final('ZeroPole', 1, 2, 'Zeros', '[]', 'Poles', '[-1 -2]', 'Gain', '2'), 1 - 2*exp(-2) + exp(-4), 1e-7);
near(final('PIDController', 1, 2, 'P', '2', 'I', '3', 'D', '1', 'N', '4'), 2 + 6 + 4*exp(-8), 1e-7);
new_system('vd'); set_param('vd', 'SaveFormat', 'Array'); add_block('built-in/Clock', 'vd/t'); add_block('built-in/Constant', 'vd/d', 'Value', '0.5'); add_block('built-in/VariableTransportDelay', 'vd/b', 'InitialOutput', '-1'); add_block('built-in/Outport', 'vd/y');
add_line('vd', {'t/1', 'd/1', 'b/1'}, {'b/1', 'b/2', 'y/1'}); o = sim('vd', 'StopTime', '2'); close_system('vd', 0);
k = o.tout > 0.51; near(o.yout(k), o.tout(k) - 0.5, 1e-9); near(o.yout(o.tout < 0.49), -1);
% Hit crossing: one point at each zero of the sine.
new_system('hc'); set_param('hc', 'SaveFormat', 'Array'); add_block('built-in/Sin', 'hc/s'); add_block('built-in/HitCross', 'hc/h'); add_block('built-in/Outport', 'hc/y'); add_line('hc', {'s/1', 'h/1'}, {'h/1', 'y/1'});
o = sim('hc', 'StopTime', '10'); close_system('hc', 0); near(o.tout(o.yout ~= 0)', [0 pi 2*pi 3*pi], 1e-9);

% --- sources ---
new_system('src'); set_param('src', 'SaveFormat', 'Array'); x = {'Sin', 'ChirpSignal', 'SignalBuilder', 'RepeatingSequence', 'FromWorkspace', 'DigitalClock'};
for k = 1:numel(x), add_block(['built-in/' x{k}], ['src/b' num2str(k)]); add_block('built-in/Outport', ['src/o' num2str(k)]); add_line('src', ['b' num2str(k) '/1'], ['o' num2str(k) '/1']); end
set_param('src/b3', 'Signals', '{[0 1 1 5; 0 1 3 3]}'); simin = [0 0; 5 10]; set_param('src/b6', 'SampleTime', '0.5');
o = sim('src', 'StopTime', '4', 'MaxStep', '0.05'); t = o.tout; y = o.yout; close_system('src', 0);
near(y(:, 1), sin(t)); near(y(:, 2), sin(2*pi*(0.1*t + 0.9/200*t.^2)), 1e-9); near(y(t < 0.99, 3), t(t < 0.99)); near(y(t > 1.01, 3), 3); near(y(:, 5), 2*t, 1e-12); k = abs(2*t - round(2*t)) > 1e-6; near(y(k, 6), floor(2*t(k))/2);
% White noise has the asked power.
new_system('wn'); set_param('wn', 'SaveFormat', 'Array'); add_block('built-in/BandLimitedNoise', 'wn/n', 'Cov', '[0.2]', 'Ts', '0.01'); add_block('built-in/Outport', 'wn/y'); add_line('wn', 'n/1', 'y/1'); o = sim('wn', 'StopTime', '100'); close_system('wn', 0);
assert(abs(var(o.yout) * 0.01 - 0.2) < 0.02 && abs(mean(o.yout)) < 0.2);

% --- routing: buses, switches, tags, stores ---
new_system('r'); set_param('r', 'SaveFormat', 'Array');
add_block('built-in/Constant', 'r/a', 'Value', '[1 2]'); add_block('built-in/Constant', 'r/b', 'Value', 'int8(5)');
add_block('built-in/BusCreator', 'r/bc'); add_block('built-in/BusCreator', 'r/bd'); add_block('built-in/BusSelector', 'r/bs', 'OutputSignals', 'in.speed,b2'); add_block('built-in/BusAssignment', 'r/ba', 'AssignedSignals', 'in.speed');
h = add_line_named('r', 'a/1', 'bc/1', 'speed'); add_line('r', 'b/1', 'bc/2'); add_line_named('r', 'bc/1', 'bd/1', 'in'); add_line_named('r', 'b/1', 'bd/2', 'b2');
add_line('r', 'bd/1', 'bs/1'); add_line('r', 'bd/1', 'ba/1'); add_block('built-in/Constant', 'r/n', 'Value', '[8 9]'); add_line('r', 'n/1', 'ba/2');
add_block('built-in/ToWorkspace', 'r/w', 'VariableName', 'bus'); add_line('r', 'ba/1', 'w/1');
add_block('built-in/Outport', 'r/o1'); add_block('built-in/Outport', 'r/o2'); add_line('r', 'bs/1', 'o1/1'); add_line('r', 'bs/2', 'o2/1');
o = sim('r', 'StopTime', '0', 'SaveFormat', 'Dataset'); d = o.yout;
assert(isequal(d{1}.Values.Data, [1 2]) && isa(d{2}.Values.Data, 'int8') && isequal(o.bus.in.speed.Data, [8 9]) && o.bus.b2.Data == 5); close_system('r', 0);
near(at0('MultiPortSwitch', {2, 10, 20, 30}), 20); near(at0('MultiPortSwitch', {7, 10, 20, 30}, 'DiagnosticForDefault', 'None'), 30);
near(at0('MultiPortSwitch', {0, 10, 20}, 'Inputs', '2', 'DataPortOrder', 'Zero-based contiguous'), 10); near(at0('IndexVector', {2, [7 8 9]}), 8);
near(at0('ManualSwitch', {1, 2}), 1); near(at0('ManualSwitch', {1, 2}, 'sw', '0'), 2);
near(at0('Demux', {1:5}, 'Outputs', '[2 -1]'), 1:5); near(at0('Demux', {1:5}, 'Outputs', '3'), 1:5);
new_system('g'); set_param('g', 'SaveFormat', 'Array'); add_block('built-in/SubSystem', 'g/s'); add_block('built-in/SubSystem', 'g/s/t'); add_block('built-in/GotoTagVisibility', 'g/v', 'GotoTag', 'Q');
add_block('built-in/Goto', 'g/s/go', 'GotoTag', 'Q', 'TagVisibility', 'scoped'); add_block('built-in/Constant', 'g/s/c', 'Value', '4'); add_line('g/s', 'c/1', 'go/1');
add_block('built-in/From', 'g/s/t/f', 'GotoTag', 'Q'); delete_line('g/s/t', 'In1/1', 'Out1/1'); add_line('g/s/t', 'f/1', 'Out1/1'); delete_line('g/s', 'In1/1', 'Out1/1'); add_line('g/s', 't/1', 'Out1/1');
add_block('built-in/Outport', 'g/y'); add_line('g', 's/1', 'y/1'); set_param('g', 'UnconnectedInputMsg', 'none'); o = sim('g', 'StopTime', '0'); near(o.yout, 4); close_system('g', 0);
% A data store counts the samples: read, add one, write.
new_system('ds'); set_param('ds', 'SaveFormat', 'Array'); add_block('built-in/DataStoreMemory', 'ds/m', 'DataStoreName', 'n', 'InitialValue', '3'); add_block('built-in/DataStoreRead', 'ds/r', 'DataStoreName', 'n', 'SampleTime', '1'); add_block('built-in/DataStoreWrite', 'ds/w', 'DataStoreName', 'n', 'SampleTime', '1');
add_block('built-in/Bias', 'ds/b', 'Bias', '1'); add_block('built-in/Outport', 'ds/y'); add_line('ds', {'r/1', 'b/1', 'r/1'}, {'b/1', 'w/1', 'y/1'}); o = sim('ds', 'StopTime', '4'); near(o.yout, (3:7)'); close_system('ds', 0);

% --- subsystems that run on conditions ---
new_system('c'); set_param('c', 'SaveFormat', 'Array'); add_block('simulink/Sources/Sine Wave', 'c/s', 'Frequency', 'pi'); add_block('simulink/Ports & Subsystems/If', 'c/if', 'IfExpression', 'u1 > 0.5', 'ElseIfExpressions', 'u1 < -0.5');
add_block('simulink/Signal Routing/Merge', 'c/m', 'Inputs', '3', 'InitialOutput', '0'); add_line('c', 's/1', 'if/1');
for k = 1:3, n = sprintf('a%d', k); add_block('simulink/Ports & Subsystems/If Action Subsystem', ['c/' n]); add_block('built-in/Bias', ['c/' n '/b'], 'Bias', num2str(10*k)); delete_line(['c/' n], 'In1/1', 'Out1/1'); add_line(['c/' n], 'In1/1', 'b/1'); add_line(['c/' n], 'b/1', 'Out1/1');
  add_line('c', 's/1', [n '/1']); add_line('c', sprintf('if/%d', k), [n '/Ifaction']); add_line('c', [n '/1'], sprintf('m/%d', k)); end
add_block('built-in/Outport', 'c/y'); add_line('c', 'm/1', 'y/1'); o = sim('c', 'Solver', 'FixedStepDiscrete', 'FixedStep', '0.13', 'StopTime', '4');
v = sin(pi * o.tout); near(o.yout, v + 10*(v > 0.5) + 20*(v < -0.5) + 30*(abs(v) <= 0.5)); close_system('c', 0);
near(at0('SwitchCase', {4}, 'CaseConditions', '{1,[3 4]}'), [0 1 0]);
% For: 1 + 2 + ... + 5 at each step, started anew each time.
new_system('fi'); set_param('fi', 'SaveFormat', 'Array'); add_block('simulink/Ports & Subsystems/For Iterator Subsystem', 'fi/f'); s = 'fi/f/'; set_param([s 'For Iterator'], 'ResetStates', 'reset');
add_block('built-in/Sum', [s 'p']); add_block('built-in/UnitDelay', [s 'z']); delete_line('fi/f', 'In1/1', 'Out1/1');
add_line('fi/f', {'For Iterator/1', 'z/1', 'p/1', 'p/1'}, {'p/1', 'p/2', 'z/1', 'Out1/1'}); add_block('built-in/Clock', 'fi/t'); add_block('built-in/Outport', 'fi/y'); add_line('fi', {'t/1', 'f/1'}, {'f/1', 'y/1'});
o = sim('fi', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '3'); near(o.yout, 15*ones(4, 1)); set_param([s 'For Iterator'], 'ResetStates', 'held'); o = sim('fi', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '3'); near(o.yout, 15*(1:4)'); close_system('fi', 0);
% While: double until the value passes 100.
new_system('wh'); set_param('wh', 'SaveFormat', 'Array'); add_block('simulink/Ports & Subsystems/While Iterator Subsystem', 'wh/w'); s = 'wh/w/'; set_param([s 'While Iterator'], 'ResetStates', 'reset', 'MaxIters', '50', 'WhileBlockType', 'do-while');
add_block('built-in/Gain', [s 'k'], 'Gain', '2'); add_block('built-in/UnitDelay', [s 'z'], 'InitialCondition', '1'); add_block('built-in/CompareToConstant', [s 'c'], 'relop', '<', 'const', '100'); delete_line('wh/w', 'In1/1', 'Out1/1');
add_line('wh/w', {'z/1', 'k/1', 'k/1', 'c/1', 'k/1'}, {'k/1', 'z/1', 'c/1', 'While Iterator/1', 'Out1/1'}); add_block('built-in/Constant', 'wh/c'); add_block('built-in/Outport', 'wh/y'); add_line('wh', {'c/1', 'w/1'}, {'w/1', 'y/1'});
o = sim('wh', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '2'); near(o.yout, [128 128 128]'); close_system('wh', 0);
% A function-call generator, a resettable subsystem and variants.
new_system('fc'); set_param('fc', 'SaveFormat', 'Array'); add_block('simulink/Ports & Subsystems/Function-Call Generator', 'fc/g', 'sample_time', '0.5'); add_block('simulink/Ports & Subsystems/Function-Call Subsystem', 'fc/f');
add_block('built-in/Bias', 'fc/f/b', 'Bias', '1'); add_block('built-in/UnitDelay', 'fc/f/z'); delete_line('fc/f', 'In1/1', 'Out1/1'); add_line('fc/f', {'z/1', 'b/1', 'b/1'}, {'b/1', 'z/1', 'Out1/1'});
add_block('built-in/Clock', 'fc/t'); add_block('built-in/Outport', 'fc/y'); add_line('fc', {'g/1', 't/1', 'f/1'}, {'f/Trigger', 'f/1', 'y/1'}); o = sim('fc', 'StopTime', '2', 'MaxStep', '0.1'); near(o.yout, floor(o.tout*2 + 1e-9) + 1); close_system('fc', 0);
new_system('re'); set_param('re', 'SaveFormat', 'Array'); add_block('simulink/Ports & Subsystems/Resettable Subsystem', 're/r'); add_block('built-in/Integrator', 're/r/i'); delete_line('re/r', 'In1/1', 'Out1/1'); add_line('re/r', {'In1/1', 'i/1'}, {'i/1', 'Out1/1'});
add_block('built-in/Constant', 're/c'); add_block('built-in/Step', 're/s', 'Time', '1.5'); add_block('built-in/Outport', 're/y'); add_line('re', {'c/1', 's/1', 'r/1'}, {'r/1', 'r/Reset', 'y/1'}); o = sim('re', 'StopTime', '2'); near(o.yout(end), 0.5, 1e-9); close_system('re', 0);
new_system('va'); set_param('va', 'SaveFormat', 'Array'); add_block('simulink/Ports & Subsystems/Variant Subsystem', 'va/v'); add_block('built-in/Constant', 'va/c', 'Value', '3'); add_block('built-in/Outport', 'va/y'); add_line('va', {'c/1', 'v/1'}, {'v/1', 'y/1'});
for k = 1:2, s = sprintf('va/v/Choice%d', k); add_block('built-in/Gain', [s '/k'], 'Gain', num2str(k*10)); delete_line(s, 'In1/1', 'Out1/1'); add_line(s, {'In1/1', 'k/1'}, {'k/1', 'Out1/1'}); end
o = sim('va', 'StopTime', '0'); near(o.yout, 30); set_param('va/v', 'LabelModeActiveChoice', 'Choice2'); o = sim('va', 'StopTime', '0'); near(o.yout, 60); close_system('va', 0);
% Commented blocks: left out, or passed through.
new_system('cm'); set_param('cm', 'SaveFormat', 'Array'); add_block('built-in/Constant', 'cm/c', 'Value', '3'); add_block('built-in/Gain', 'cm/k', 'Gain', '5'); add_block('built-in/Outport', 'cm/y'); add_line('cm', {'c/1', 'k/1'}, {'k/1', 'y/1'});
set_param('cm/k', 'Commented', 'through'); o = sim('cm', 'StopTime', '0'); near(o.yout, 3); set_param('cm/k', 'Commented', 'on'); o = sim('cm', 'StopTime', '0'); near(o.yout, 0); close_system('cm', 0);

% --- user code ---
near(at0('MATLABFcn', {[1 2]}, 'MATLABFcn', 'u.^2 + 1'), [2 5]); near(at0('MATLABFcn', {0}, 'MATLABFcn', 'cos'), 1); near(at0('Fcn', {[3 4]}, 'Expr', 'hypot(u(1), u(2))'), 5);
near(sampled('MATLABFunction', u, 'Script', sprintf('function y = f(u)\npersistent s\nif isempty(s), s = 0; end\ns = s + u; y = s;\nend')), cumsum(u));
gg = 6; near(at0('MATLABFunction', {2}, 'Script', sprintf('function [y, m] = f(u, gg)\ny = u*gg; m = [u; gg];\nend'), 'ParameterNames', 'gg'), [12 2 6]);

% --- checks ---
s = fails(@() sampled('Assertion', [1 1 0]')); assert(strcmp(s.identifier, 'Simulink:Blocks:AssertionAssert') && contains(s.message, 'time 2'));
s = fails(@() sampled('CheckStaticUpperBound', [1 2 3]', 'max', '2')); assert(contains(s.message, 'time 2')); sampled('CheckStaticRange', [1 2 3]', 'max', '3', 'min', '1');
s = fails(@() sampled('CheckDiscreteGradient', [1 1.5 9]')); assert(contains(s.message, 'time 2'));
s = fails(@() at0('MultiPortSwitch', {9, 1, 2, 3})); assert(contains(s.message, 'control input is 9'));

function near(a, b, tol)
if nargin < 3, tol = 1e-10; end
if isscalar(b), b = b * ones(size(a)); end
if ~isequal(size(a), size(b)) || any(abs(double(a(:)) - double(b(:))) > tol), a, b, error('Values differ.'); end
end
function s = fails(f)
s = []; try, f(); catch s, end
assert(~isempty(s), 'An error was expected.');
end
function o = wired(m, kind, n, args)
% A block with its outputs led to the model's outputs.
if exist('bdIsLoaded') && bdIsLoaded(m), close_system(m, 0); end
new_system(m); set_param(m, 'SaveFormat', 'Array'); add_block(['simulink/x/' kind], [m '/b'], args{:}); q = get_param([m '/b'], 'Ports');
for k = 1:q(2), add_block('built-in/Outport', sprintf('%s/y%d', m, k)); add_line(m, sprintf('b/%d', k), sprintf('y%d/1', k)); end
assert(q(1) == n, sprintf('%s has %d inputs.', kind, q(1))); o = q(2);
end
function y = outof(kind, u, varargin)
wired('t0', kind, numel(u), varargin);
for k = 1:numel(u), v = u{k}; assignin('base', sprintf('in_%d', k), v); add_block('built-in/Constant', sprintf('t0/u%d', k), 'Value', sprintf('in_%d', k)); add_line('t0', sprintf('u%d/1', k), sprintf('b/%d', k)); end
o = sim('t0', 'StopTime', '0', 'SaveFormat', 'Dataset'); y = o.yout{1}.Values.Data;
end
function y = at0(kind, u, varargin)
outof(kind, u, varargin{:}); o = sim('t0', 'StopTime', '0'); y = double(o.yout(1, :));
end
function y = chain(kinds, u, args)
new_system('ch'); set_param('ch', 'SaveFormat', 'Array');
for k = 1:numel(kinds), add_block(['simulink/x/' kinds{k}], sprintf('ch/b%d', k), args{k}{:}); q = get_param(sprintf('ch/b%d', k), 'Ports');
  if k > 1, for j = 1:q(1), add_line('ch', sprintf('b%d/%d', k-1, j), sprintf('b%d/%d', k, j)); end, end, end
for k = 1:numel(u), add_block('built-in/Constant', sprintf('ch/u%d', k), 'Value', mat2str(u{k})); add_line('ch', sprintf('u%d/1', k), sprintf('b1/%d', k)); end
for j = 1:q(2), add_block('built-in/Outport', sprintf('ch/y%d', j)); add_line('ch', sprintf('b%d/%d', numel(kinds), j), sprintf('y%d/1', j)); end
o = sim('ch', 'StopTime', '0'); y = o.yout(1, :); close_system('ch', 0);
end
function y = sampled(kind, u, varargin)
% Samples at 0, 1, 2 and so on; each column goes to one input.
wired('ts', kind, size(u, 2), varargin);
for k = 1:size(u, 2), assignin('base', sprintf('in_%d', k), [(0:size(u, 1)-1)' u(:, k)]); add_block('built-in/FromWorkspace', sprintf('ts/u%d', k), 'VariableName', sprintf('in_%d', k)); add_line('ts', sprintf('u%d/1', k), sprintf('b/%d', k)); end
o = sim('ts', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', num2str(size(u, 1) - 1)); y = []; if any(strcmp(o.who, 'yout')), y = double(o.yout); end
end
function y = final(kind, u, tf, varargin)
wired('tc', kind, 1, varargin); add_block('built-in/Constant', 'tc/u', 'Value', num2str(u)); add_line('tc', 'u/1', 'b/1');
o = sim('tc', 'StopTime', num2str(tf), 'RelTol', '1e-9', 'AbsTol', '1e-10'); y = o.yout(end, :);
end
function h = add_line_named(m, a, b, n)
s = get_param(m, 'Blocks'); h = 0; f = get_param([m '/' strtok(a, '/')], 'PortHandles');
if ~get_param(f.Outport(1), 'Connected') || true, add_line(m, a, b); end
set_param(f.Outport(1), 'Name', n);
end
