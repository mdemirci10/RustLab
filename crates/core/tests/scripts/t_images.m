% Picture files: what is written comes back, and files of other programs are read.
d = tempname; mkdir(d); F = @(n) fullfile(d, n); % other scripts change the current folder at the same time
fx = fullfile(getenv('CARGO_MANIFEST_DIR'), 'tests', 'fixtures'); % set by cargo
g = uint8(reshape(0:11, 3, 4) * 20); rgb = cat(3, g, g + 5, 255 - g); deep = uint16(double(rgb) * 257 - 1);
map = [0 0 0; 1 0 0; 0 1 0; 0 0 1]; x = uint8([0 1 2; 3 2 1]);

% Formats without loss
for f = {'png', 'bmp', 'tif'}
    n = F(['a.' f{1}]);
    imwrite(rgb, n); r = imread(n); assert(isequal(r, rgb) && isa(r, 'uint8'), n)
    imwrite(x, map, n); [r, m] = imread(n); assert(isequal(r, x) && isequal(m(1:4, :), map), n)
    imwrite(double(x) + 1, map, n); assert(isequal(imread(n), x), n)
    i = imfinfo(n); assert(i.Width == 3 && i.Height == 2 && strcmp(i.ColorType, 'indexed') && i.BitDepth == 8, n)
    imwrite(double(g) / 255, n); [r, m] = imread(n); assert(isequal(r, g), n)
end
for f = {'png', 'tif'}, n = F(['b.' f{1}]); imwrite(deep, n); r = imread(n); assert(isequal(r, deep) && isa(r, 'uint16')); imwrite(deep(:, :, 1), n); assert(isequal(imread(n), deep(:, :, 1))), end
l = logical([1 0 1 1 0 0 1 0 1; 0 1 0 0 1 1 0 1 0]); imwrite(l, F('l.png')); r = imread(F('l.png')); assert(islogical(r) && isequal(r, l))
i = imfinfo(F('l.png')); assert(i.BitDepth == 1 && strcmp(i.ColorType, 'grayscale') && isempty(i.Colormap))
imwrite(rgb, F('noext'), 'png'); assert(isequal(imread(F('noext')), rgb) && isequal(imread(F('noext'), 'png'), rgb))
for c = {'none', 'lzw', 'deflate', 'packbits'}, imwrite(rgb, F('c.tif'), 'Compression', c{1}); assert(isequal(imread(F('c.tif')), rgb), c{1}), end

% Alpha: the third output, or laid on a background
al = [0 0.5 1 1; 1 1 1 1; 0 0 0 1]; imwrite(rgb, F('al.png'), 'Alpha', al); [r, m, q] = imread(F('al.png'));
assert(isequal(r, rgb) && isempty(m) && isequal(q, uint8(round(al * 255))))
r = imread(F('al.png')); assert(all(r(1, 1, :) == 0) && isequal(r(2, :, :), rgb(2, :, :)) && r(1, 2, 3) == round(double(rgb(1, 2, 3)) * 128 / 255))
r = imread(F('al.png'), 'BackgroundColor', [1 0 0]); assert(isequal(squeeze(r(1, 1, :))', uint8([255 0 0])))
i = imfinfo(F('al.png')); assert(i.BitDepth == 32 && strcmp(i.Transparency, 'alpha') && strcmp(i.ColorType, 'truecolor'))

% JPEG loses a little, less with a higher quality
[u, v] = meshgrid(linspace(0, 1, 64)); s = uint8(255 * cat(3, u, v, (u + v) / 2)); e = @(n) max(abs(double(reshape(imread(n), [], 1)) - double(s(:))));
imwrite(s, F('q.jpg')); imwrite(s, F('q100.jpg'), 'Quality', 100); assert(e(F('q.jpg')) < 20 && e(F('q100.jpg')) < 6 && dir(F('q100.jpg')).bytes > dir(F('q.jpg')).bytes)
imwrite(s(:, :, 1), F('g.jpeg')); assert(isequal(size(imread(F('g.jpeg'))), [64 64])); i = imfinfo(F('q.jpg')); assert(strcmp(i.Format, 'jpg') && i.BitDepth == 24)

% GIF: maps and several frames; TIFF: several pages
imwrite(x, map, F('x.gif'), 'LoopCount', Inf, 'DelayTime', 0.1); [r, m] = imread(F('x.gif')); assert(isequal(r, x) && isequal(m, map))
imwrite(3 - x, map(4:-1:1, :), F('x.gif'), 'WriteMode', 'append'); r = imread(F('x.gif'), 'Frames', 'all'); assert(isequal(size(r), [2 3 1 2]) && isequal(r(:, :, 1, 2), x) && isequal(imread(F('x.gif'), 2), 3 - x))
i = imfinfo(F('x.gif')); assert(numel(i) == 2 && isequal(i(2).Colormap, map(4:-1:1, :)))
imwrite(s, F('s.gif')); [r, m] = imread(F('s.gif')); assert(isequal(size(r), [64 64]) && size(m, 2) == 3 && mean(abs(m(double(r(:)) + 1, 1) - double(reshape(s(:, :, 1), [], 1)) / 255)) < 0.06)
imwrite(g, F('p.tif')); imwrite(rgb, F('p.tif'), 'WriteMode', 'append'); assert(isequal(imread(F('p.tif'), 2), rgb) && isequal(imread(F('p.tif'), 'Index', 1), g) && numel(imfinfo(F('p.tif'))) == 2)

% Made by Pillow: palettes, one with transparency, and frames that cover a part of the picture
[r, m, q] = imread(fullfile(fx, 'palette.png')); assert(isequal(r, uint8([0 1; 2 3])) && isequal(m(2:3, :), [1 0 0; 0 1 0]) && isequal(q, uint8([0 255; 255 255])))
[r, m] = imread(fullfile(fx, 'palette.tif')); assert(isequal(r, uint8([0 1; 2 3])) && isequal(round(m(2:3, :)), [1 0 0; 0 1 0]))
[r, m] = imread(fullfile(fx, 'moving.gif'), 'Frames', 'all'); at = @(k, i, j) m(double(r(i, j, 1, k)) + 1, :);
assert(isequal(size(r), [8 8 1 3]) && isequal(at(1, 1, 1), [1 0 0]) && isequal(at(2, 3, 3), [0 0 1]) && isequal(at(2, 8, 8), [1 0 0]) && isequal(at(3, 6, 6), [0 1 0]) && isequal(at(3, 3, 3), [0 0 1]))
[r, m] = imread(fullfile(fx, 'moving.gif'), 3); assert(isequal(m(double(r(3, 3)) + 1, :), [0 0 1]) && isequal(m(double(r(1, 1)) + 1, :), [1 0 0]))

[r, m] = imread(fullfile(fx, 'bilevel.bmp')); assert(isequal(r, uint8([1 0 1; 0 1 1])) && isequal(m, [0 0 0; 1 1 1]))

% Display and errors
h = imshow(rgb); imshow(x, map); imshow(F('a.png')); image(x); colormap(map); saveas(gcf, F('f.png')); assert(size(imread(F('f.png')), 3) == 3)
fails = @(f, m) assert(contains(message(f), m), message(f));
fails(@() imread(F('none.png')), 'does not exist'); fails(@() imwrite(rgb, F('a.xyz')), 'extension'); fails(@() imwrite(ones(2, 2, 2), F('a.png')), 'M-by-N')
fails(@() imwrite(deep, F('a.jpg')), 'uint8'); fails(@() imread(F('x.gif'), 5), 'between 1 and 2'); fails(@() imwrite(rgb, F('a.jpg'), 'Alpha', al), 'PNG'); fails(@() imwrite(int8(1), F('a.png')), 'int8')
f = fopen(F('bad.png'), 'w'); fprintf(f, 'text'); fclose(f); fails(@() imread(F('bad.png')), 'format')
close all; rmdir(d, 's');

function m = message(f)
m = '';
try, f(); catch e, m = e.message; end
end
