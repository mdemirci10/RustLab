% --- geometry ---
near = @(a, b, e) assert(isequal(size(a), size(b)) && all(abs(double(a(:)) - double(b(:))) <= e));
[u, v] = transformPointsForward(affine2d([1 0 0; 0 1 0; 3 2 1]), 1, 1); assert(isequal([u v], [4 3]))
I = imgaussfilt(phantom(96), 1); assert(isequal(imwarp(I, affine2d(eye(3))), I)); [b, R] = imwarp(I, rigidtform2d(90, [0 0])); assert(isequal(b, rot90(I, -1)) && isequal(R.XWorldLimits, [-96.5 -0.5]))
R = imref2d(size(I)); T0 = [cosd(8) sind(8) 0; -sind(8) cosd(8) 0; 4 -6 1]; J = imwarp(I, affine2d(T0), 'OutputView', R); t = imregcorr(I, imtranslate(I, [5 -3]), 'translation'); near(t.T(3, 1:2), [5 -3], 0.05)
t = imregcorr(I, J, 'rigid'); near(t.T(1:2, 1:2), T0(1:2, 1:2), 0.02); [o, m] = imregconfig('monomodal'); t = imregtform(I, J, 'rigid', o, m); near(t.T, T0, 1e-4)
A = [1.05 0.04 0; -0.06 0.97 0; 2 -3 1]; J = 0.7 * imwarp(I, affine2d(A), 'OutputView', R) + 0.1; t = imregtform(I, J, 'affine', o, m); near(t.T, A, 1e-4)
P = [1 1; 5 2; 7 9; 2 8]; H = [1 .1 .01; .2 1.1 -.02; 3 4 1]; [x, y] = transformPointsForward(projective2d(H), P(:, 1), P(:, 2)); t = fitgeotrans(P, [x y], 'projective'); near(t.T, H, 1e-12); near(transformPointsInverse(t, [x y]), P, 1e-11)
t = fitgeotform2d(P, 2 * transformPointsForward(rigidtform2d(30, [5 6]), P), 'similarity'); near([t.Scale t.RotationAngle t.Translation], [2 30 10 12], 1e-10)
threw = 0; try, affine2d([1 2 3; 4 5 6; 7 8 9]); catch, threw = 1; end, try, fitgeotrans(P(1:2, :), P(1:2, :), 'affine'); catch, threw = threw + 1; end, assert(threw == 2)

% --- segmentation and shapes ---
[x, y] = meshgrid(1:80, 1:60); b = hypot(x - 25, y - 30) < 16 | hypot(x - 50, y - 30) < 16; D = -bwdist(~b); D(~b) = Inf; L = watershed(imhmin(D, 1)); L(~b) = 0;
assert(numel(unique(L(L > 0))) == 2 && L(30, 20) ~= L(30, 55)); assert(isequal(watershed([1 2 3 2 1]), uint8([1 1 0 2 2])))
I = phantom(64); [R, xp] = radon(I, 0:179); assert(isequal(size(R), [95 180]) && isequal(xp([1 end])', [-47 47])); near(sum(R), repmat(sum(I(:)), 1, 180), 1e-9); J = iradon(R, 0:179, 64); assert(sqrt(mean((J(:) - I(:)).^2)) < 0.1)
[x, y] = meshgrid(1:120, 1:100); I = imgaussfilt(0.2 + 0.6 * (hypot(x - 40.3, y - 50) < 15) + 0.6 * (hypot(x - 85, y - 40.5) < 20), 0.8); [c, r] = imfindcircles(I, [10 25]); near([c r], [40.3 50 15; 85 40.5 20], 0.3); near(imfindcircles(1 - I, [10 25], 'ObjectPolarity', 'dark'), c, 1e-6)
g = im2uint8(0.4 + 0.05 * x / 120 + 0.02 * mod(floor(x / 5) + floor(y / 5), 2)); h = adapthisteq(g); assert(isa(h, 'uint8') && isequal(size(h), size(g)) && std2(h) > 1.3 * std2(g))
G = graycomatrix([0 0 1 1; 0 0 1 1; 0 2 2 2; 2 2 3 3], 'NumLevels', 4, 'GrayLimits', [0 3]); assert(isequal(G, [2 2 1 0; 0 2 0 0; 0 0 3 1; 0 0 0 1])); s = graycoprops(G); near([s.Contrast s.Energy], [7 1/6 * 12] / 12, 1e-12)
assert(nnz(bwconvhull(logical(eye(5)))) == 5); M = 100 * ones(16, 'uint8'); assert(all(reshape(demosaic(M, 'rggb') == 100, [], 1)));
assert(isequal(size(imfuse(zeros(4, 6), ones(5, 3))), [5 6 3]))

% --- features and views ---
B = zeros(60); B(20:40, 20:40) = 1; assert(isequal(sortrows(corner(B)), [20 20; 20 40; 40 20; 40 40])); p = detectFASTFeatures(B); assert(p.Count == 4); p = detectMinEigenFeatures(B); near(sortrows(round(p.Location)), [20 20; 20 40; 40 20; 40 40], 1)
rng(1); I = mat2gray(imgaussfilt(rand(120), 1.2)); T = [cosd(10) sind(10) 0; -sind(10) cosd(10) 0; 5 -4 1]; J = imwarp(I, affine2d(T), 'OutputView', imref2d(size(I)));
[f1, p1] = extractFeatures(I, detectHarrisFeatures(I)); [f2, p2] = extractFeatures(J, detectHarrisFeatures(J)); m = matchFeatures(f1, f2, 'MaxRatio', 0.9, 'MatchThreshold', 30); [t, in] = estimateGeometricTransform2D(p1.Location(m(:, 1), :), p2.Location(m(:, 2), :), 'similarity');
near(t.T, T, 0.1); assert(nnz(in) > 20); assert(isequal(size(extractHOGFeatures(I(1:64, 1:64))), [1 1764]))
X = [rand(20, 2) * 2 - 1, 4 + rand(20, 1)]; K = [500 0 320; 0 500 240; 0 0 1]; Q = K * [cosd(8) 0 sind(8) -1; 0 1 0 0.1; -sind(8) 0 cosd(8) 0]; P = K * eye(3, 4); f = @(P) (P(1:2, :) * [X, ones(20, 1)]' ./ (P(3, :) * [X, ones(20, 1)]'))'; p = f(P); q = f(Q);
F = estimateFundamentalMatrix(p, q); near(sum([q ones(20, 1)] .* ([p ones(20, 1)] * F'), 2), zeros(20, 1), 1e-9); near(triangulate(p, q, P, Q), X, 1e-8)
A = rand(60, 120); d = disparityBM(A(:, 1:100), A(:, 8:107), 'DisparityRange', [0 16]); near(median(d(:), 'omitnan'), 7, 1e-3)
c = cameraIntrinsics([500 500], [320 240], [480 640], 'RadialDistortion', [-0.2 0.05]); q = undistortPoints([400 300], c); x = (q - [320 240]) / 500; r = x * x'; near(x * (1 - 0.2 * r + 0.05 * r^2) * 500 + [320 240], [400 300], 1e-9)

% --- motion and tracks ---
I = mat2gray(imgaussfilt(rand(80), 2)); J = imtranslate(I, [0.4 -0.3]); k = 20:60; o = opticalFlowLK('NoiseThreshold', 1e-5); estimateFlow(o, I); f = estimateFlow(o, J); near([median(f.Vx(k, k), 'all'), median(f.Vy(k, k), 'all')], [0.4 -0.3], 0.02)
o = opticalFlowHS('Smoothness', 1e-3, 'MaxIteration', 200); estimateFlow(o, I); f = estimateFlow(o, J); near([mean(f.Vx(k, k), 'all'), mean(f.Vy(k, k), 'all')], [0.4 -0.3], 0.03)
near(bboxOverlapRatio([0 0 10 10], [5 0 10 10; 20 0 1 1]), [1/3 0], 1e-12); [b, s] = selectStrongestBbox([0 0 10 10; 1 1 10 10; 50 50 5 5], [.5; .9; .3]); assert(isequal(s, [.9; .3]))
[a, t, d] = assignDetectionsToTracks([1 2 9; 9 1 9], 3); assert(isequal(a, uint32([1 1; 2 2])) && isempty(t) && d == 3)
k = configureKalmanFilter('ConstantVelocity', [0 0], [1 1], [1e-4 1e-4], 0.1); for i = 1:40, predict(k); correct(k, [i 2*i]); end, near(predict(k), [41 82], 0.05)
D = vision.ForegroundDetector('NumTrainingFrames', 10, 'InitialVariance', 0.01); for i = 1:20, F = 0.5 + 0.01 * randn(40); if i == 20, F(10:20, 12:24) = 1; end, m = D(F); end, B = vision.BlobAnalysis('MinimumBlobArea', 20); [a, c, b] = B(m); assert(a == 143 && isequal(c, [18 15]) && isequal(b, int32([12 10 13 11])))
J = insertShape(zeros(40, 60, 'uint8'), 'rectangle', [5 5 20 10], 'Color', 'red'); assert(isequal(squeeze(J(5, 5, :))', uint8([255 0 0])) && all(J(8, 8, :) == 0)); J = insertText(zeros(20, 40), [1 1], 'I'); assert(size(J, 3) == 3 && any(J(:)))

% --- blocks ---
new_system('vis'); set_param('vis', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '4'); add = @(n, k, varargin) add_block(['simulink/x/' n], ['vis/' k], varargin{:});
V = zeros(48, 64, 5); for k = 1:5, V(11:20, 6 + 4 * k:15 + 4 * k, k) = 1; end
add('Video From Workspace', 'V', 'Signal', 'V'); add('Autothreshold', 'T', 'Scale', '0.5'); add('Blob Analysis', 'B', 'MaxCount', '3'); add('Draw Shapes', 'D'); add('Video Viewer', 'S', 'OpenAtSimulationStart', 'off'); add('Optical Flow', 'O', 'Method', 'Lucas-Kanade');
for k = {'b', 'n', 'f', 'd', 'e', 'w', 'h', 'r', 'g', 'c'}, add('To Workspace', ['W' k{1}], 'VariableName', k{1}); end
add('Edge Detection', 'E'); add('Warp', 'A', 'Matrix', '[1 0 2; 0 1 3; 0 0 1]'); add('2-D Histogram', 'H', 'NumBins', '2'); add('Resize', 'R'); add('Color Space Conversion', 'G'); add('Corner Detection', 'C', 'MaxCount', '4');
for w = {'V/1', 'T/1'; 'T/1', 'B/1'; 'V/1', 'D/1'; 'B/3', 'D/2'; 'D/1', 'S/1'; 'V/1', 'O/1'; 'B/3', 'Wb/1'; 'B/4', 'Wn/1'; 'O/1', 'Wf/1'; 'D/1', 'Wd/1'; 'V/1', 'E/1'; 'E/1', 'We/1'; 'V/1', 'A/1'; 'A/1', 'Ww/1'; 'V/1', 'H/1'; 'H/1', 'Wh/1'; 'V/1', 'R/1'; 'R/1', 'Wr/1'; 'D/1', 'G/1'; 'G/1', 'Wg/1'; 'V/1', 'C/1'; 'C/1', 'Wc/1'}', add_line('vis', w{1}, w{2}); end
for k = {'B/1', 'B/2', 'C/2'}, add('Terminator', ['Z' k{1}([1 3])]); add_line('vis', k{1}, ['Z' k{1}([1 3]) '/1']); end
o = sim('vis'); x = o.b.Data; assert(isequal(size(x), [3 4 5]) && isequal(x(1, :, 1), [10 11 10 10]) && isequal(x(1, :, 5), [26 11 10 10]) && all(x(2, :, 2) == -1)); assert(isequal(o.n.Data(:)', ones(1, 5)))
d = o.d.Data; assert(isequal(size(d), [48 64 3 5]) && isequal(squeeze(d(11, 10, :, 1))', [1 0 0])); f = o.f.Data; assert(~isreal(f) && isequal(size(f), [48 64 5]) && mean(real(f(13:18, 14, 3))) >= 0); w = o.w.Data; assert(isequal(w(4:end, 3:end, 2), V(1:end-3, 1:end-2, 2)))
h = o.h.Data; assert(isequal(h(1, :), [48 * 64 - 100, 100]) && isequal(size(o.r.Data), [24 32 5]) && isequal(size(o.g.Data), [48 64 5]) && islogical(o.e.Data)); near(sortrows(o.c.Data(:, :, 1)), [10 11; 10 20; 19 11; 19 20], 0.6); close_system('vis', 0)
add = @(n, k, varargin) add_block(["simulink/x/" + n], "vis/" + k, varargin{:}); % One of every kind runs.
new_system('vis'); set_param('vis', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '2'); I = mat2gray(imgaussfilt(rand(48, 48), 1)); C = cat(3, I, I.^2, 1 - I); add('Image From Workspace', 'I', 'Value', 'I'); add('Image From Workspace', 'C', 'Value', 'C'); add('Image From Workspace', 'Q', 'Value', 'I(5:20,9:30)'); add('Image From Workspace', 'P', 'Value', '[10 10; 20 20]'); add('Image From Workspace', 'L', 'Value', 'I>0.5'); add('Digital Clock', 'K', 'SampleTime', '1');
one = {'Image Data Type Conversion', 'Image Complement', 'Contrast Adjustment', 'Histogram Equalization', 'Gamma Correction', 'Demosaic', '2-D FIR Filter', '2-D Median Filter', 'Gaussian Pyramid', 'Erosion', 'Dilation', 'Opening', 'Closing', 'Top-hat', 'Bottom-hat', 'Rotate', 'Translate', '2-D FFT', '2-D DCT', '2-D Mean', '2-D Standard Deviation', '2-D Median', '2-D Minimum', '2-D Maximum', 'Foreground Detector', '2-D IFFT', '2-D IDCT', 'Find Local Maxima'}; two = {'2-D Convolution', 'Q'; '2-D Correlation', 'Q'; 'PSNR', 'I'; 'Block Matching', 'I'; 'Stereo Disparity', 'I'; 'Template Matching', 'Q'; 'Draw Markers', 'P'; 'Compositing', 'I'; 'Insert Text', 'K'; 'Label', ''; 'Hough Transform', ''};
for k = 1:numel(one), b = sprintf('x%d', k); add(one{k}, b); add_line('vis', 'I/1', [b '/1']); end
for k = 1:size(two, 1), b = sprintf('y%d', k); add(two{k, 1}, b); if strcmp(two{k, 1}, 'Insert Text'), set_param(['vis/' b], 'Variables', 'on', 'Text', 't = %g'); end, if isempty(two{k, 2}), add_line('vis', 'L/1', [b '/1']); else, add_line('vis', 'I/1', [b '/1']); add_line('vis', [two{k, 2} '/1'], [b '/2']); end, end
set_param('vis/y4', 'BlockSize', '8'); add('To Workspace', 'W', 'VariableName', 'loc'); add_line('vis', 'y6/1', 'W/1'); f = [tempname '.gif']; add('To Multimedia File', 'F', 'FileName', f); add_line('vis', 'y9/1', 'F/1'); warning off, o = sim('vis'); warning on
assert(isequal(o.loc.Data(1, :), [9 5] + [10 7])); [x, m] = imread(f, 'Frames', 'all'); assert(size(x, 4) == 3 && ~isequal(x(:, :, 1, 1), x(:, :, 1, 3))); close_system('vis', 0)
new_system('vis'); set_param('vis', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '3'); add('From Multimedia File', 'M', 'FileName', f, 'SampleTime', '1'); add('To Workspace', 'W', 'VariableName', 'v'); add_line('vis', 'M/1', 'W/1'); o = sim('vis'); assert(isequal(size(o.v.Data), [48 48 3 4]) && isequal(o.v.Data(:, :, :, 1), o.v.Data(:, :, :, 4))); close_system('vis', 0); delete(f)
threw = 0; try, estimateGeometricTransform2D([1 1; 2 2], [1 1; 2 2], 'affine'); catch, threw = 1; end, assert(threw == 1)
[L, C] = imsegkmeans(uint8([10 11 200; 12 201 199]), 2); assert(isequal(sort(C), uint8([11; 200])) && L(1) == L(2) && L(1) ~= L(4)); [q, w] = matchpairs([1 9; 9 2; 5 5], 4); assert(isequal(q, [1 1; 2 2]) && w == 3)
