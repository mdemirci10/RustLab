% Image processing against scikit-image, scipy and PIL (checksums of whole results), documented results and closed forms.
[x, y] = meshgrid(1:28, 1:24); I = uint8(floor(120 + 60 * sin(x / 3) .* cos(y / 2.7) + 30 * sin(3.1 * x .* y) + .5)); D = double(I) / 255;
B = ((x - 8) .^ 2 + (y - 8) .^ 2 < 36 & (x - 8) .^ 2 + (y - 8) .^ 2 > 5) | (abs(x - 20 + .5 * (y - 12)) < 2.5 & abs(y - 12) < 9) | sin(5.3 * x .* y + x) > .985 | (x > 24 & y < 3);

% colors
F = [0 0 0; 255 255 255; 7 7 7; 200 30 90; 10 250 120; 90 80 255; 255 128 0] / 255; near(hsv2rgb(rgb2hsv(F)), F); near(lab2rgb(rgb2lab(F)), F, 1e-6); near(ycbcr2rgb(rgb2ycbcr(F)), F, 1e-6);
near([ck(rgb2hsv(F)), ck(rgb2ycbcr(F) * 255)], [10.0671195825 2763.46674998]);
near([ck(rgb2lab(F))], [509.851131259], 0.0001);

% filters
near([ck(imgaussfilt(D, 1.5)), ck(imfilter(D, [1 2 3; 4 5 6; 7 8 10], 'symmetric')), ck(imfilter(D, [1 2 3; 4 5 6; 7 8 10], 'conv')), ck(imboxfilt(D, 5))], [311.908731801 14261.8958144 13606.5367597 312.236006997]);
near([ck(medfilt2(I)), ck(medfilt2(I, [5 5], 'symmetric')), ck(imgradient(D)), ck(stdfilt(D))], [76760.2030643 79258.073444 360.858335764 62.5225631944]);

% morphology
near([ck(imdilate(B, ones(3))), ck(imerode(B, ones(3))), ck(imdilate(I, ones(3))), ck(imerode(I, ones(3)))], [458.846612906 53.5843400326 103231.425717 56580.856146]);
near([ck(imdilate(B, strel('disk', 3, 0))), ck(imerode(B, strel('disk', 3, 0))), ck(imdilate(I, strel('disk', 3, 0))), ck(imerode(I, strel('disk', 3, 0)))], [622.016046993 0 116303.247525 43474.1138941]);
near([ck(imdilate(B, strel('diamond', 2))), ck(imerode(B, strel('diamond', 2))), ck(imdilate(I, strel('diamond', 2))), ck(imerode(I, strel('diamond', 2)))], [531.148287016 13.3007737636 107447.952192 52148.7675579]);
near([ck(imdilate(B, [0 1 1; 1 1 0; 0 0 0])), ck(imerode(B, [0 1 1; 1 1 0; 0 0 0])), ck(imfill(B, 'holes')), ck(imfill(I, 'holes'))], [333.906666217 107.956802027 219.334516603 84037.6296807]);
near([ck(imclearborder(B)), ck(bwareaopen(B, 6)), ck(imreconstruct(I - 25, I)), ck(imregionalmax(I))], [109.68115326 184.182904591 77516.1036315 71.1648931842]);
near([ck(bwmorph(B, 'thin', Inf)), ck(bwmorph(B, 'thin')), ck(double(bwdist(B, 'cityblock'))), ck(double(bwdist(B, 'chessboard')))], [69.6104555877 109.464476967 1038.58291713 779.53053396]);
near([ck([bweuler(B), bweuler(B, 4)])], [73.2417236899]);
near([ck(double(bwdist(B)))], [872.845351422], 1e-06);

% regions, with the second moment of a pixel (1/12) included in the axes
s = regionprops(B, I, 'all'); [~, i] = sort([s.Area], 'descend'); s = s(i); s = s([s.Area] > 20);
near([ck(max(max(bwlabel(B)))), ck([s.Area]), ck(cat(1, s.Centroid)), ck(cat(1, s.BoundingBox))], [34.9879487114 345.002867428 65.7744431028 105.174510083]);
near([ck([s.MajorAxisLength]), ck([s.MinorAxisLength]), ck(mod([s.Orientation], 180)), ck([s.ConvexArea])], [73.0991611225 33.4796207991 208.689864987 459.63869653]);
near([ck([s.EulerNumber]), ck(cat(1, s.WeightedCentroid)), ck([s.MeanIntensity]), ck([s.FilledArea])], [1.90929742683 67.3707637042 410.216163263 379.99081614]);

% resizing (away from the border, where PIL leaves pixels out) and rotation
near([ck(imrotate(D, 20, 'bilinear', 'crop')(8:17, 8:21)), ck(imrotate(D, 20, 'nearest', 'crop')(8:17, 8:21))], [68.9015702158 69.3590467696]);
near([ck(imresize(D, [14 19], 'box')(5:end-4, 5:end-4)), ck(imresize(D, [48 56], 'box')(9:end-8, 9:end-8)), ck(imresize(D, [14 19], 'bilinear')(5:end-4, 5:end-4)), ck(imresize(D, [48 56], 'bilinear')(9:end-8, 9:end-8))], [34.0226147849 607.293887421 33.9562679673 606.314890181], 2e-05);
near([ck(imresize(D, [14 19], 'bicubic')(5:end-4, 5:end-4)), ck(imresize(D, [48 56], 'bicubic')(9:end-8, 9:end-8)), ck(imresize(D, [14 19], 'lanczos3')(5:end-4, 5:end-4)), ck(imresize(D, [48 56], 'lanczos3')(9:end-8, 9:end-8))], [34.0732077654 606.729707002 34.0740781507 606.68662846], 2e-05);

% comparison, thresholds and lines
J = uint8(double(I) + 12 * sin(7 * x + 3 * y)); [~, v] = ssim(J, I); T = D(11:15, 9:16); n = normxcorr2(T, D); [H, t, r] = hough(B); [~, k] = max(n(:)); assert(k == 15 + 15 * 28);
near([ck(v(6:end-5, 6:end-5)), ck(psnr(J, I)), ck(immse(J, I)), ck(entropy(I))], [242.47794348 54.3752070214 133.484724125 12.9598446915]);
near([ck(n(5:end-4, 8:end-7)), ck(imbinarize(I)), ck(max(H(:))), ck(sum(H(:)))], [-8.15347074858 346.971539926 47.878245605 67618.8145621]);

% classes, contrast and arithmetic
assert(isequal(im2uint8([0 .5 1 2]), uint8([0 128 255 255])) && isequal(im2uint8(uint16([0 65535 257])), uint8([0 255 1])) && im2uint16(uint8(255)) == 65535 && isa(im2single(I), 'single') && isequal(im2double(uint16(65535)), 1));
near(mat2gray([1 2 5]), [0 .25 1]); near(imadjust([0 .5 .6 1], [.25 .75], []), [0 .5 .7 1]); near(imadjust(.25, [0 1], [0 1], .5), .5); near(imadjust([0 .25 1], [], [1 0]), [1 .75 0]); near(stretchlim(uint8(0:255)), [2; 253] / 255); [c, b] = imhist(uint8([0 0 255])); assert(isequal(c([1 256])', [2 1]) && b(end) == 255);
assert(isequal(histeq(repmat(uint8(100:103), 4, 1), 4), repmat(uint8([0 85 170 255]), 4, 1)) && graythresh([0 0 1 1]) > 0 && graythresh([0 0 1 1]) < 1 && isequal(imquantize([1 5 9], [3 7]), [1 2 3])); q = multithresh([ones(1, 9), 5 * ones(1, 9), 9 * ones(1, 9)], 2); assert(q(1) > 1 && q(1) < 5 && q(2) > 5 && q(2) < 9);
k = uint8([10 20; 30 40]); assert(isequal(imadd(k, 230), uint8([240 250; 255 255])) && isequal(imsubtract(k, 15), uint8([0 5; 15 25])) && isequal(immultiply(k, .5), uint8([5 10; 15 20])) && isequal(imabsdiff(k, k'), uint8([0 10; 10 0])) && imcomplement(uint8(10)) == 245 && isequal(imcomplement(true), false));
assert(isequal(ind2rgb([1 2], [1 0 0; 0 0 1]), cat(3, [1 0], [0 0], [0 1])) && isequal(im2bw([.4 .6], .5), logical([0 1])) && isequal(size(label2rgb([0 1 2])), [1 3 3])); near(ind2gray(uint8([0 1]), [0 0 0; 1 1 1]), [0 255]);
u = [ones(20, 20), .2 * ones(20, 20)] .* (1 - .3 * (mod((1:20)', 5) == 0)); assert(~isequal(imbinarize(u), imbinarize(u, 'adaptive')));

% filters and elements known from the documentation
near(fspecial('disk', 2), [0 .0170 .0381 .0170 0; .0170 .0784 .0796 .0784 .0170; .0381 .0796 .0796 .0796 .0381; .0170 .0784 .0796 .0784 .0170; 0 .0170 .0381 .0170 0], 6e-5); near(fspecial('gaussian')(2, :), [.0838 .6193 .0838], 6e-5); near(fspecial('log')(3, 3), -4.9048, 6e-5); near(fspecial('motion', 9, 0), ones(1, 9) / 9); near(fspecial('laplacian', 0), [0 1 0; 1 -4 1; 0 1 0]); near(sum(sum(fspecial('motion', 9, 30))), 1);
s = strel('disk', 5); assert(isequal(size(s.Neighborhood), [9 9]) && isequal(size(getnhood(strel('disk', 15))), [29 29]) && isequal(getnhood(strel('diamond', 1)), logical([0 1 0; 1 1 1; 0 1 0])) && isequal(getnhood(strel('line', 5, 0)), true(1, 5)) && contains(evalc('s'), 'flat structuring element'));
assert(isequal(padarray([1 2; 3 4], [1 1], 'symmetric'), [1 1 2 2; 1 1 2 2; 3 3 4 4; 3 3 4 4]) && isequal(padarray([1 2], [0 2], 'circular', 'post'), [1 2 1 2]) && isequal(padarray([1 2], [1 0], 9, 'pre'), [9 9; 1 2]) && isequal(padarray(1:2, [0 2], 'replicate'), [1 1 1 2 2 2]));

% edges and gradients of a step
S = zeros(20); S(:, 11:end) = 1; [e, t] = edge(S); near(t, sqrt(.1)); assert(isequal(find(any(e)), 11) && nnz(e) == 20 && ~any(any(edge(S, 'sobel', 'horizontal'))) && isequal(find(any(edge(S, 'canny'))), 10)); [~, d] = imgradient(S); assert(d(10, 10) == 0); [~, d] = imgradient(S'); assert(d(10, 10) == -90);
[X, Y] = meshgrid(-40:40); K = X .^ 2 + Y .^ 2 < 25 ^ 2; e = edge(double(K), 'canny'); r = hypot(X(e), Y(e)); assert(nnz(e) > 120 && all(abs(r - 24.5) < 2)); s = regionprops(K, 'Perimeter', 'Circularity', 'EquivDiameter'); near(s.Perimeter, 2 * pi * 24.7, .03); near(s.Circularity, 1, .05); near(s.EquivDiameter, 2 * sqrt(nnz(K) / pi));

% shapes, lines and boundaries
E = false(20); E(5:15, 8) = 1; E(10, 8:14) = 1; [r, c] = find(bwmorph(E, 'endpoints')); assert(isequal([r c], [5 8; 15 8; 10 14])); [r, c] = find(bwmorph(E, 'branchpoints')); assert(isequal([r c], [10 8]) && nnz(bwmorph(E, 'spur', 2)) == 11 && nnz(bwperim(ones(5))) == 16);
assert(isequal(bwmorph([1 0 1], 'bridge'), true(1, 3)) && isequal(bwmorph([1 0; 0 1], 'diag'), true(2)) && nnz(bwmorph([0 0 0; 0 1 0; 0 0 0], 'clean')) == 0 && isequal(bwmorph([1 1 1; 1 0 1; 1 1 1], 'fill'), true(3)));
L = eye(60); [H, t, r] = hough(L); p = houghpeaks(H); assert(t(p(2)) == -45 && r(p(1)) == 0 && H(p(1), p(2)) == 60); l = houghlines(L, t, r, p); assert(isequal([l.point1 l.point2], [1 1 60 60]));
[b, l, n] = bwboundaries(padarray([1 1 1; 1 0 1; 1 1 1], [1 1])); assert(n == 1 && numel(b) == 2 && isequal(b{1}(1, :), [2 2]) && size(b{1}, 1) == 9 && l(3, 3) == 2); c = bwconncomp(eye(3), 4); assert(c.NumObjects == 3 && isequal(c.PixelIdxList, {1, 5, 9}) && isequal(labelmatrix(c), uint8(diag(1:3))));
assert(isequal(bwselect(eye(3) > 0, 2, 2, 4), logical(diag([0 1 0]))) && isequal(bwareafilt(logical([1 1 0 1]), 1), logical([1 1 0 0])) && isequal(imfill(logical([1 1 1; 1 0 1; 1 1 1]), [2 2]), true(3)) && isequal(bwhitmiss([0 0 0; 0 1 0; 0 0 0], [0 0 0; 0 1 0; 0 0 0], [0 1 0; 1 0 1; 0 1 0]), logical([0 0 0; 0 1 0; 0 0 0])));
[k, a] = convhull([0 1 1 0 .5], [0 0 1 1 .5]); assert(a == 1 && isequal(k', [1 2 3 4 1])); [in, on] = inpolygon([.5 1 2], [.5 .5 .5], [0 1 1 0], [0 0 1 1]); assert(isequal(in, logical([1 1 0])) && isequal(on, logical([0 1 0])) && nnz(poly2mask([1.5 4.5 4.5 1.5], [1.5 1.5 3.5 3.5], 5, 5)) == 6);

% geometry, blocks and noise
assert(isequal(imrotate(magic(3), 90), rot90(magic(3))) && isequal(size(imrotate(ones(10, 20), 30)), [19 23]) && isequal(imresize([1 2; 3 4], 2, 'nearest'), kron([1 2; 3 4], ones(2))) && isequal(size(imresize(ones(10, 20, 3), [5 NaN])), [5 10 3]) && isequal(size(imcrop(magic(9), [2 3 4 2])), [3 5]) && isequal(imtranslate([1 2 3], [1 0]), [0 1 2]));
assert(isequal(blockproc(magic(4), [2 2], @(b) sum(b.data(:))), 34 * ones(2)) && isequal(im2col(magic(3), [2 2]), [8 3 1 5; 3 4 5 9; 1 5 6 7; 5 9 7 2]) && isequal(col2im(im2col(magic(4), [2 2], 'distinct'), [2 2], [4 4], 'distinct'), magic(4)) && isequal(nlfilter(magic(3), [3 3], @(b) sum(b(:))), conv2(magic(3), ones(3), 'same')));
assert(isequal(checkerboard(1, 1), [0 .7; 1 0]) && isequal(size(checkerboard), [80 80])); near(max(max(phantom(64))), 1); rng(2); near(std2(imnoise(.5 * ones(200), 'gaussian', 0, .01)), .1, .02); near(mean2(imnoise(.5 * ones(200), 'salt & pepper', .1) ~= .5), .1, .02); w = wiener2(.5 + .1 * randn(80), [5 5]); assert(std2(w(5:76, 5:76)) < .05);
near(abs(ifft2(fft2([1 2; 3 4], 3, 3))), [1 2 0; 3 4 0; 0 0 0]); near(conv2([1 2], [1 3 1], magic(4), 'same'), conv2(magic(4), [1; 2] * [1 3 1], 'same'));
imhist(I); imshow(label2rgb(bwlabel(B))); close all; assert(fails(@() edge(ones(3, 3, 3))) && fails(@() edge(I, 'foo')) && fails(@() strel('foo', 3)) && fails(@() imresize(I, 0)) && fails(@() immse(1, [1 2])) && fails(@() regionprops(B, 'Foo')) && fails(@() fspecial('foo')));

% results as tables
bw = false(20); bw(3:6, 4:9) = true; bw(12:15, 12:14) = true;
R = regionprops('table', bw, 'Area', 'Centroid'); assert(istable(R) && isequal(R.Area, [24; 12]) && isequal(R.Centroid, [6.5 4.5; 13 13.5]) && isequal(R, regionprops(bw, 'table', 'Area', 'Centroid')))

function s = ck(a)
    a = double(a(:)); s = sum(a .* sin((1:numel(a))')) + sum(a);
end
function near(a, b, tol)
    if nargin < 3, tol = 1e-9; end
    a = double(a(:)); b = double(b(:));
    if numel(a) ~= numel(b) || ~all(abs(a - b) <= tol * max(1, abs(b))), disp(a.'), disp(b.'), error('Values differ.'); end
end
function t = fails(f)
    t = false;
    try, f(); catch, t = true; end
end
