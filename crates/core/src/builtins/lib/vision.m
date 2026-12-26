% Geometry, registration and segmentation of images.
function T = geocheck_(T, n, affine)
    if ~isequal(size(T), [3 3]) || any(~isfinite(T(:))), error('images:geotrans:invalidMatrix', 'The matrix %s must be 3-by-3 with finite values.', n); end
    if abs(det(T)) < 1e-14 * max(norm(T)^3, realmin), error('images:geotrans:singularTransformationMatrix', 'The matrix %s must not be singular.', n); end
    v = T(3, :); if n == 'T', v = T(:, 3).'; end
    if affine && any(abs(v - [0 0 1]) > 1e-12), error('images:geotrans:invalidAffineMatrix', 'The last %s of %s must be [0 0 1].', vpick_(n == 'T', 'column', 'row'), n); end
end
function r = vpick_(c, a, b), if c, r = a; else, r = b; end, end
function [u, v] = geoapply_(T, x, y)
    x = double(x); y = double(y); w = T(1, 3) * x + T(2, 3) * y + T(3, 3);
    u = (T(1, 1) * x + T(2, 1) * y + T(3, 1)) ./ w; v = (T(1, 2) * x + T(2, 2) * y + T(3, 2)) ./ w;
end
function varargout = tformfwd(t, varargin), [varargout{1:max(nargout, 1)}] = transformPointsForward(t, varargin{:}); end
function varargout = tforminv(t, varargin), [varargout{1:max(nargout, 1)}] = transformPointsInverse(t, varargin{:}); end
function R = affineOutputView(s, t, varargin)
    o = imoptions_(struct('BoundsStyle', 'centerOutput'), varargin); R = imref2d(s(1:2)); [x, y] = outputLimits(t, R.XWorldLimits, R.YWorldLimits);
    switch lower(o.BoundsStyle)
        case 'sameasinput'
        case 'centeroutput', R = imref2d(s(1:2), mean(x) + [-0.5 0.5] * s(2), mean(y) + [-0.5 0.5] * s(1));
        case 'followoutput', n = max(ceil([diff(y), diff(x)] - 1e-9), 1); R = imref2d(n, mean(x) + [-0.5 0.5] * n(2), mean(y) + [-0.5 0.5] * n(1));
        otherwise, error('images:affineOutputView', 'BoundsStyle must be centerOutput, followOutput or sameAsInput.');
    end
end
function [b, R] = imwarp(a, varargin)
    if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    in = imref2d([size(a, 1), size(a, 2)]); if isa(varargin{1}, 'imref2d'), in = varargin{1}; varargin(1) = []; end
    t = varargin{1}; varargin(1) = []; m = 'bilinear';
    if ~isempty(varargin) && any(strcmpi(varargin{1}, {'linear', 'bilinear', 'nearest', 'cubic', 'bicubic'})), m = lower(char(varargin{1})); varargin(1) = []; end
    if strcmp(m, 'linear'), m = 'bilinear'; elseif strcmp(m, 'cubic'), m = 'bicubic'; end
    o = imoptions_(struct('OutputView', [], 'FillValues', 0, 'SmoothEdges', false), varargin);
    if isnumeric(t)
        if size(t, 3) ~= 2 || size(t, 1) ~= size(a, 1) || size(t, 2) ~= size(a, 2), error('images:imwarp:displacement', 'A displacement field must be as large as the image, with two pages.'); end
        [x, y] = meshgrid(1:size(a, 2), 1:size(a, 1)); R = in; b = sample_(a, x + double(t(:, :, 1)), y + double(t(:, :, 2)), m, double(o.FillValues)); return
    end
    if ~isa(t, 'geotform_'), error('images:imwarp:tform', 'The transformation must be a geometric transformation object, such as affinetform2d, or a displacement field.'); end
    R = o.OutputView;
    if isempty(R)
        [x, y] = outputLimits(t, in.XWorldLimits, in.YWorldLimits); p = [in.PixelExtentInWorldY, in.PixelExtentInWorldX]; n = max(ceil([diff(y), diff(x)] ./ p - 1e-9), 1);
        if any(~isfinite(n)) || prod(n) > 1e9, error('images:imwarp:size', 'The warped image would be too large.'); end
        R = imref2d(n, mean(x) + [-0.5 0.5] * n(2) * p(2), mean(y) + [-0.5 0.5] * n(1) * p(1));
    end
    [x, y] = meshgrid(1:R.ImageSize(2), 1:R.ImageSize(1)); [x, y] = intrinsicToWorld(R, x, y); [x, y] = transformPointsInverse(t, x, y); [x, y] = worldToIntrinsic(in, x, y);
    x = snap_(x); y = snap_(y); b = sample_(a, x, y, m, double(o.FillValues));
end
function x = snap_(x), r = round(x); k = abs(x - r) < 1e-9; x(k) = r(k); end
function t = fitgeotrans(m, f, kind, varargin), T = geofit_(m, f, lower(char(kind))); if strcmpi(kind, 'projective'), t = projective2d(T); else, t = affine2d(T); end, end
function t = fitgeotform2d(m, f, kind, varargin)
    T = geofit_(m, f, lower(char(kind))); k = lower(char(kind));
    switch k, case 'projective', t = projtform2d(T.'); case 'similarity', t = simtform2d(T.'); case 'rigid', t = rigidtform2d(T.'); otherwise, t = affinetform2d(T.'); end
end
function T = geofit_(m, f, kind)
    m = double(m); f = double(f); n = size(m, 1); if ~isequal(size(m), size(f)) || size(m, 2) ~= 2, error('images:geotrans:differentNumbersOfControlPoints', 'Give two N-by-2 lists of matching points.'); end
    need = struct('nonreflectivesimilarity', 2, 'similarity', 2, 'rigid', 2, 'reflectivesimilarity', 3, 'affine', 3, 'projective', 4); if ~isfield(need, kind), error('images:geotrans:kind', 'Unknown kind of transformation ''%s''.', kind); end
    if n < need.(kind), error('images:geotrans:requiredNonCollinearPoints', 'A transformation of this kind needs at least %d points.', need.(kind)); end
    % Moved to the middle and scaled, the equations are well conditioned.
    [m, A] = middle_(m); [f, B] = middle_(f); o = ones(n, 1); z = zeros(n, 1);
    switch kind
        case {'nonreflectivesimilarity', 'similarity', 'rigid'}
            if strcmp(kind, 'rigid')
                p = (m - mean(m)) / A(1); q = (f - mean(f)) / B(1); [U, ~, V] = svd(p' * q); Q = V * diag([1, sign(det(V * U'))]) * U';
                mm = -A(3, 1:2) / A(1); ff = -B(3, 1:2) / B(1); T = [Q.', [0; 0]; ff + mean(q) - (mm + mean(p)) * Q.', 1]; return
            end
            r = [m(:, 1), m(:, 2), o, z; m(:, 2), -m(:, 1), z, o] \ f(:); T = [r(1), -r(2), 0; r(2), r(1), 0; r(3), r(4), 1];
        case {'affine', 'reflectivesimilarity'}, if rank([m, o]) < 3, error('images:geotrans:requiredNonCollinearPoints', 'The points must not lie on one line.'); end, T = [[m, o] \ f, [0; 0; 1]];
        case 'projective', x = m(:, 1); y = m(:, 2); u = f(:, 1); v = f(:, 2); [~, S, V] = svd([x, y, o, z, z, z, -u .* x, -u .* y, -u; z, z, z, x, y, o, -v .* x, -v .* y, -v]);
            if S(8, 8) < 1e-9 * S(1), error('images:geotrans:requiredNonCollinearPoints', 'Three of four points must not lie on one line.'); end, T = reshape(V(:, 9), 3, 3);
    end
    T = A * T / B; T = T / T(3, 3); if ~strcmp(kind, 'projective'), T(:, 3) = [0; 0; 1]; end
end
function [p, A] = middle_(p), c = mean(p, 1); s = max(sqrt(mean(sum((p - c).^2, 2)) / 2), realmin); if s < 1e-12, s = 1; end, p = (p - c) / s; A = [1/s 0 0; 0 1/s 0; -c/s 1]; end
function [t, peak] = imregcorr(a, b, kind, varargin)
    if nargin < 3, kind = 'similarity'; end, a = double(imgray_(a)); b = double(imgray_(b));
    if ~strcmpi(kind, 'translation')
        % Turn and scale show as a shift between the spectra in logarithmic polar coordinates.
        n = 2 ^ nextpow2(max([size(a), size(b)])); [A, r] = logpolar_(a, n); [B, r] = logpolar_(b, n); [d, ~] = phasepeak_(A, B); ang = d(2) * 180 / size(A, 1); s = r ^ d(1); if strcmpi(kind, 'rigid'), s = 1; end
        best = -Inf;
        for q = [0 180]
            M = [cosd(ang + q), sind(ang + q), 0; -sind(ang + q), cosd(ang + q), 0; 0 0 1]; M(1:2, 1:2) = M(1:2, 1:2) * s; w = imwarp(a, affine2d(M), 'OutputView', imref2d(size(b))); [d, p] = phasepeak_(w, b);
            if p > best, best = p; T = M; T(3, 1:2) = d; end
        end
        t = affine2d(T); peak = best; return
    end
    [d, peak] = phasepeak_(a, b); t = affine2d([1 0 0; 0 1 0; d, 1]);
end
function [L, r] = logpolar_(a, n)
    a = a - mean(a(:)); [h, w] = size(a); a = a .* (vhann_(h) * vhann_(w).'); F = abs(fftshift(fft2(a, n, n))); [x, y] = meshgrid((0:n-1) / n - 0.5); H = cos(pi * x) .* cos(pi * y); F = F .* (1 - H) .* (2 - H);
    r = (n / 2) ^ (1 / n); [k, th] = meshgrid(0:n-1, (0:n-1) * pi / n); q = r .^ k; L = interp2(1:n, 1:n, log(1 + F), n / 2 + 1 + q .* cos(th), n / 2 + 1 + q .* sin(th), 'linear', 0);
end
function w = vhann_(n), w = 0.5 - 0.5 * cos(2 * pi * (0:n-1).' / max(n - 1, 1)); end
function [d, p] = phasepeak_(a, b)
    s = max(size(a), size(b)); n = 2 .^ nextpow2(s); F = fft2(b - mean(b(:)), n(1), n(2)) .* conj(fft2(a - mean(a(:)), n(1), n(2))); c = real(ifft2(F ./ max(abs(F), eps(max(abs(F(:)))) + realmin)));
    [p, k] = max(c(:)); [i, j] = ind2sub(n, k); q = @(v, k, m) c(mod(v - 1, n(1)) + 1, mod(k - 1, n(2)) + 1);
    f = @(l, m, r) vpick_(l + r - 2 * m == 0, 0, 0.5 * (l - r) / (l + r - 2 * m)); dy = f(q(i - 1, j), p, q(i + 1, j)); dx = f(q(i, j - 1), p, q(i, j + 1));
    d = [j - 1, i - 1]; m = n([2 1]); d = d - m .* (d >= m / 2) + (abs([dx, dy]) < 1) .* [dx, dy];
end
function [o, m] = imregconfig(kind)
    if ~any(strcmpi(kind, {'monomodal', 'multimodal'})), error('images:imregconfig', 'The configuration must be monomodal or multimodal.'); end
    o = struct('GradientMagnitudeTolerance', 1e-4, 'MinimumStepLength', 1e-5, 'MaximumStepLength', 0.0625, 'MaximumIterations', 100, 'RelaxationFactor', 0.5); m = struct('Kind', lower(kind));
end
function t = imregtform(a, b, kind, opt, metric, varargin)
    % Least squares over a pyramid, by Gauss and Newton; brightness and contrast are fitted along the way.
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    o = imoptions_(struct('InitialTransformation', [], 'PyramidLevels', 3, 'DisplayOptimization', false), varargin); a = double(imgray_(a)); b = double(imgray_(b)); kind = lower(char(kind));
    np = struct('translation', 2, 'rigid', 3, 'similarity', 4, 'affine', 6); if ~isfield(np, kind), error('images:imregtform:kind', 'The transformation must be translation, rigid, similarity or affine.'); end
    if nargin > 4 && isfield(metric, 'Kind') && strcmp(metric.Kind, 'multimodal'), warning('images:imregtform:metric', 'Mutual information is not available; least squares with free contrast is used.'); end
    s = max(max(abs(a(:))), max(abs(b(:)))); if s > 0, a = a / s; b = b / s; end
    if isempty(o.InitialTransformation), t = imregcorr(a, b, 'translation'); T = t.T; else, T = rows_(o.InitialTransformation); end
    its = 100; if nargin > 3 && isstruct(opt), its = opt.MaximumIterations; end
    for l = o.PyramidLevels - 1:-1:0
        f = 2 ^ l; if min([size(a), size(b)]) / f < 16 && l > 0, continue, end
        A = vshrink_(a, f); B = vshrink_(b, f); D = [f 0 0; 0 f 0; (1 - f) / 2 * [1 1], 1]; M = inv(D * T / D); % from fixed to moving
        [x, y] = meshgrid(1:size(B, 2), 1:size(B, 1)); [gx, gy] = gradient(A); cx = mean(x(:)); cy = mean(y(:));
        for i = 1:its
            [u, v] = geoapply_(M, x, y); w = sample_(A, u, v, 'bilinear', NaN); k = ~isnan(w); if nnz(k) < 16, break, end
            ix = sample_(gx, u, v, 'bilinear', 0); iy = sample_(gy, u, v, 'bilinear', 0); ix = ix(k); iy = iy(k); X = x(k) - cx; Y = y(k) - cy;
            switch kind
                case 'translation', J = [ix, iy];
                case 'rigid', J = [ix, iy, rotscale_(ix, iy, X, Y, M)];
                case 'similarity', [r, q] = rotscale_(ix, iy, X, Y, M); J = [ix, iy, r, q];
                case 'affine', J = [ix, iy, ix .* X, ix .* Y, iy .* X, iy .* Y];
            end
            r = B(k); p = [J, w(k), ones(nnz(k), 1)] \ r; g = p(end-1); if ~(g > 0.05), g = 1; end, p = p(1:end-2) / g; C = [1 0 0; 0 1 0; -cx -cy 1];
            switch kind
                case 'translation', M(3, 1:2) = M(3, 1:2) + p.';
                case {'rigid', 'similarity'}, z = [cos(p(3)), sin(p(3)); -sin(p(3)), cos(p(3))]; if numel(p) > 3, z = z * exp(p(4)); end, L = M(1:2, 1:2); c = [cx, cy] * L + M(3, 1:2); L = L * z; M = [L, [0; 0]; c + p(1:2).' - [cx, cy] * L, 1];
                case 'affine', M = M + C * [p(3), p(5), 0; p(4), p(6), 0; p(1), p(2), 0];
            end
            if max(abs(p) .* [1; 1; max(cx, cy) * ones(numel(p) - 2, 1)]) < 1e-4, break, end
        end
        T = D \ inv(M) * D;
    end
    T(:, 3) = [0; 0; 1]; t = affine2d(T);
end
function [r, q] = rotscale_(ix, iy, X, Y, M), U = X * M(1, 1) + Y * M(2, 1); V = X * M(1, 2) + Y * M(2, 2); r = -ix .* V + iy .* U; q = ix .* U + iy .* V; end
function b = vshrink_(a, f), if f == 1, b = a; return, end, n = floor(size(a) / f); a = a(1:n(1) * f, 1:n(2) * f); b = squeeze(mean(mean(reshape(a, f, n(1), f, n(2)), 1), 3)); b = reshape(b, n); end
function [b, R] = imregister(a, f, kind, varargin), if nargin < 5, error('MATLAB:minrhs', 'Not enough input arguments. Use imregister(moving, fixed, kind, optimizer, metric).'); end, R = imref2d([size(f, 1), size(f, 2)]); b = imwarp(a, imregtform(a, f, kind, varargin{:}), 'OutputView', R); end

% --- segmentation, contrast, projections ---
function L = watershed(D, conn)
    if nargin < 2, conn = 8; end, if ndims(D) > 2, error('images:watershed:dims', 'Only images in the plane are supported.'); end
    if ~isequal(conn, 4) && ~isequal(conn, 8), error('images:watershed:conn', 'Connectivity must be 4 or 8.'); end
    D = double(D); if any(isnan(D(:))), error('images:watershed:nan', 'The image must not contain NaN.'); end
    M = bwlabel(imregionalmin(D, conn), conn); L = watershed_(D, M, conn); n = max(M(:)); if n < 256, L = uint8(L); elseif n < 65536, L = uint16(L); end
end
function b = adapthisteq(a, varargin)
    o = imoptions_(struct('NumTiles', [8 8], 'ClipLimit', 0.01, 'NBins', 256, 'Range', 'full', 'Distribution', 'uniform', 'Alpha', 0.4), varargin); if ndims(a) > 2, error('images:adapthisteq:gray', 'A grayscale image is expected.'); end
    x = imunit_(a); s = size(x); t = double(o.NumTiles); if any(t < 2), error('images:adapthisteq:tiles', 'NumTiles must be at least [2 2].'); end
    if ~(o.ClipLimit >= 0 && o.ClipLimit <= 1), error('images:adapthisteq:clip', 'ClipLimit must be between 0 and 1.'); end
    % All tiles get the same even size; the image is mirrored to fill them.
    d = ceil(s ./ t); d = max(d + mod(d, 2), 2); e = d .* t - s; pre = floor(e / 2); if any(e > s), error('images:adapthisteq:small', 'The image is too small for so many tiles.'); end
    p = padarray(padarray(x, pre, 'symmetric', 'pre'), e - pre, 'symmetric', 'post'); nb = o.NBins; k = min(floor(p * (nb - 1) + 0.5), nb - 1) + 1; lo = 0; hi = 1; if strcmpi(o.Range, 'original'), lo = min(x(:)); hi = max(x(:)); end
    np = prod(d); least = ceil(np / nb); lim = least + round(o.ClipLimit * (np - least)); maps = zeros(nb, t(1), t(2));
    for i = 1:t(1), for j = 1:t(2)
        q = k((i-1)*d(1)+1:i*d(1), (j-1)*d(2)+1:j*d(2)); h = clip_(accumarray(q(:), 1, [nb 1]), lim); c = cumsum(h) / np;
        switch lower(o.Distribution)
            case 'uniform', c = lo + (hi - lo) * c;
            case 'rayleigh', v = 1 - exp(-1 / (2 * o.Alpha ^ 2)); c = lo + (hi - lo) * sqrt(-2 * o.Alpha ^ 2 * log(max(1 - v * c, eps)));
            case 'exponential', v = 1 - exp(-o.Alpha); c = lo + (hi - lo) * -log(1 - v * c) / o.Alpha;
            otherwise, error('images:adapthisteq:distribution', 'The distribution must be uniform, rayleigh or exponential.');
        end
        maps(:, i, j) = min(c, hi);
    end, end
    y = ((1:size(p, 1)).' - 0.5) / d(1) + 0.5; z = ((1:size(p, 2)) - 0.5) / d(2) + 0.5; i0 = min(max(floor(y), 1), t(1)); i1 = min(floor(y) + 1, t(1)); j0 = min(max(floor(z), 1), t(2)); j1 = min(floor(z) + 1, t(2)); wy = y - floor(y); wx = z - floor(z);
    g = @(i, j) reshape(maps(k + nb * (i - 1) + nb * t(1) * (j - 1)), size(k)); b = (1 - wy) .* ((1 - wx) .* g(i0, j0) + wx .* g(i0, j1)) + wy .* ((1 - wx) .* g(i1, j0) + wx .* g(i1, j1));
    b = imlike_(b(pre(1)+1:pre(1)+s(1), pre(2)+1:pre(2)+s(2)), a);
end
function h = clip_(h, lim)
    over = sum(max(h - lim, 0)); n = numel(h); add = floor(over / n); up = lim - add; k = h > lim; m = h > up & ~k; over = over - sum(lim - h(m)); h(k | m) = lim; r = ~(k | m); h(r) = h(r) + add; over = over - add * nnz(r);
    j = 1; while over > 0, st = max(floor(n / over), 1); for q = j:st:n, if h(q) < lim, h(q) = h(q) + 1; over = over - 1; if over == 0, break, end, end, end, j = j + 1; if j > n, j = 1; if all(h >= lim), break, end, end, end
end
function [R, xp] = radon(I, th)
    if nargin < 2, th = 0:179; end, I = double(I); if ndims(I) > 2, error('images:radon:dims', 'A grayscale image is expected.'); end, s = size(I); c = floor((s + 1) / 2);
    r = ceil(norm(s - floor((s - 1) / 2) - 1)) + 1; xp = (-r:r).'; R = zeros(2 * r + 1, numel(th)); [x, y] = meshgrid((1:s(2)) - c(2), c(1) - (1:s(1))); k = I ~= 0; x = x(k); y = y(k); v = I(k) / 4;
    % Every pixel is four points with a quarter of its value; each is shared by the two nearest bins.
    x = [x - 0.25; x - 0.25; x + 0.25; x + 0.25]; y = [y - 0.25; y + 0.25; y - 0.25; y + 0.25]; v = [v; v; v; v];
    for j = 1:numel(th), p = x * cosd(th(j)) + y * sind(th(j)) + r + 1; f = floor(p); w = p - f; if ~isempty(p), R(:, j) = accumarray([f; f + 1], [v .* (1 - w); v .* w], [2 * r + 1, 1]); end, end
end
function [I, H] = iradon(R, th, varargin)
    m = 'linear'; win = 'ram-lak'; d = 1; N = []; R = double(R); if isscalar(th), th = (0:size(R, 2)-1) * th; end, if numel(th) ~= size(R, 2), error('images:iradon:theta', 'There must be one angle for every column of R.'); end
    for k = 1:numel(varargin), v = varargin{k}; if isnumeric(v) && ~isempty(v), if v <= 1, d = v; else, N = floor(v); end, elseif any(strcmpi(v, {'nearest', 'linear', 'spline', 'pchip', 'cubic'})), m = lower(char(v)); elseif ~isempty(v), win = lower(char(v)); end, end
    if isempty(N), N = 2 * floor(size(R, 1) / (2 * sqrt(2))); end, L = size(R, 1); n = max(64, 2 ^ nextpow2(2 * L)); H = [];
    if ~strcmp(win, 'none')
        k = 0:n/2; f = zeros(1, n / 2 + 1); f(1) = 1 / 4; f(2:2:end) = -1 ./ (pi * k(2:2:end)).^2; f = [f, f(end-1:-1:2)]; H = 2 * real(fft(f)); H = H(1:n/2+1); w = 2 * pi * k / n;
        switch win
            case 'ram-lak'
            case 'shepp-logan', H(2:end) = H(2:end) .* (sin(w(2:end) / (2 * d)) ./ (w(2:end) / (2 * d)));
            case 'cosine', H(2:end) = H(2:end) .* cos(w(2:end) / (2 * d));
            case 'hamming', H(2:end) = H(2:end) .* (0.54 + 0.46 * cos(w(2:end) / d));
            case 'hann', H(2:end) = H(2:end) .* (1 + cos(w(2:end) / d)) / 2;
            otherwise, error('images:iradon:filter', 'Unknown filter ''%s''.', win);
        end
        H(w > pi * d) = 0; H = [H, H(end-1:-1:2)].'; q = real(ifft(fft(R, n) .* H)); R = q(1:L, :);
    end
    c = floor((N + 1) / 2); [x, y] = meshgrid((1:N) - c, c - (1:N)); I = zeros(N); z = ceil(L / 2); u = (1:L).' - z;
    for j = 1:numel(th), t = x * cosd(th(j)) + y * sind(th(j)); I = I + reshape(interp1(u, R(:, j), t(:), m, 0), N, N); end, I = I * pi / (2 * numel(th));
end
function [c, r, m] = imfindcircles(A, rr, varargin)
    o = imoptions_(struct('ObjectPolarity', 'bright', 'Sensitivity', 0.85, 'EdgeThreshold', [], 'Method', 'PhaseCode'), varargin); c = []; r = []; m = []; rr = double(rr(:).');
    if any(rr <= 0 | rr ~= fix(rr)) || numel(rr) > 2 || numel(rr) == 2 && rr(1) > rr(2), error('images:imfindcircles:radius', 'The radius must be a positive whole number or a range of two.'); end
    if ~any(strcmpi(o.ObjectPolarity, {'bright', 'dark'})), error('images:imfindcircles:polarity', 'ObjectPolarity must be bright or dark.'); end
    if islogical(A), A = imfilter(double(A), fspecial('gaussian', 5, 1), 'replicate'); else, A = imunit_(imgray_(A)); end, if max(A(:)) == min(A(:)), return, end
    [gx, gy] = imgradientxy(A); g = hypot(gx, gy); t = o.EdgeThreshold; if isempty(t), t = graythresh(g / max(g(:))); end, [y, x] = find(g > t * max(g(:))); if isempty(x), return, end, k = sub2ind(size(A), y, x);
    R = rr(1):0.5:rr(end); if isscalar(R), w = 1 / (2 * pi * R); else, L = log(R); w = exp(1i * ((L - L(1)) / (L(end) - L(1)) * 2 * pi - pi)) ./ (2 * pi * R); end
    if strcmpi(o.ObjectPolarity, 'bright'), R = -R; end, s = size(A); X = round(x - R .* gx(k) ./ g(k)); Y = round(y - R .* gy(k) ./ g(k)); W = repmat(w, numel(x), 1); q = X >= 1 & X <= s(2) & Y >= 1 & Y <= s(1); if ~any(q(:)), return, end
    H = accumarray([Y(q), X(q)], real(W(q)), s) + 1i * accumarray([Y(q), X(q)], imag(W(q)), s); a = abs(H); f = a; if all(s >= 5), f = medfilt2(a, [5 5]); end, h = max(1 - o.Sensitivity, 0); f = imhmax(f, h); b = imregionalmax(f) & f > 0;
    p = regionprops(b, a, 'WeightedCentroid'); if isempty(p), return, end, c = vertcat(p.WeightedCentroid); c = c(all(isfinite(c), 2), :); m = a(sub2ind(s, round(c(:, 2)), round(c(:, 1)))); [m, i] = sort(m, 'descend'); c = c(i, :); i = m >= h; c = c(i, :); m = m(i);
    if isscalar(rr), r = rr * ones(size(m)); else, v = angle(H(sub2ind(s, round(c(:, 2)), round(c(:, 1))))); r = exp((v + pi) / (2 * pi) * (L(end) - L(1)) + L(1)); end
end
function h = viscircles(varargin)
    if ~isempty(varargin) && isscalar(varargin{1}) && ishghandle(varargin{1}), varargin(1) = []; end, c = varargin{1}; r = varargin{2}; o = imoptions_(struct('Color', 'r', 'LineStyle', '-', 'LineWidth', 2, 'EnhanceVisibility', true), varargin(3:end)); t = [linspace(0, 2 * pi, 90), NaN];
    x = c(:, 1) + r(:) * cos(t); y = c(:, 2) + r(:) * sin(t); k = ishold; hold on; q = plot(reshape(x.', [], 1), reshape(y.', [], 1), 'Color', o.Color, 'LineStyle', o.LineStyle, 'LineWidth', o.LineWidth); if ~k, hold off; end, if nargout, h = q; end
end
function varargout = graycomatrix(I, varargin)
    o = imoptions_(struct('NumLevels', [], 'GrayLimits', getrangefromclass(I), 'Offset', [0 1], 'Symmetric', false), varargin); n = o.NumLevels; if isempty(n), n = 8; if islogical(I), n = 2; end, end, I = double(I); l = double(o.GrayLimits); if isempty(l), l = [min(I(:)), max(I(:))]; end
    if l(1) == l(2), S = ones(size(I)); else, S = min(max(floor((I - l(1)) * n / (l(2) - l(1))) + 1, 1), n); end, S(isnan(I)) = NaN; [r, c] = size(I); G = zeros(n, n, size(o.Offset, 1));
    for k = 1:size(o.Offset, 1), d = o.Offset(k, :); i = max(1, 1 - d(1)):min(r, r - d(1)); j = max(1, 1 - d(2)):min(c, c - d(2)); a = S(i, j); b = S(i + d(1), j + d(2)); q = ~isnan(a) & ~isnan(b); if any(q(:)), G(:, :, k) = accumarray([a(q), b(q)], 1, [n n]); end, if o.Symmetric, G(:, :, k) = G(:, :, k) + G(:, :, k).'; end, end
    varargout = {G, S};
end
function s = graycoprops(G, p)
    if nargin < 2, p = 'all'; end, a = {'Contrast', 'Correlation', 'Energy', 'Homogeneity'}; if ischar(p) || isstring(p), if strcmpi(p, 'all'), p = a; else, p = cellstr(p); end, end, [c, r] = meshgrid(1:size(G, 2), 1:size(G, 1)); s = struct();
    for q = p, v = zeros(1, size(G, 3)); n = a(strcmpi(q{1}, a)); if isempty(n), error('images:graycoprops', 'Unknown property ''%s''.', q{1}); end
        for k = 1:numel(v), g = G(:, :, k) / sum(sum(G(:, :, k))); switch n{1}, case 'Contrast', v(k) = sum(sum((r - c).^2 .* g)); case 'Energy', v(k) = sum(g(:).^2); case 'Homogeneity', v(k) = sum(sum(g ./ (1 + abs(r - c))));
            case 'Correlation', mr = sum(r(:) .* g(:)); mc = sum(c(:) .* g(:)); v(k) = sum((r(:) - mr) .* (c(:) - mc) .* g(:)) / sqrt(sum((r(:) - mr).^2 .* g(:)) * sum((c(:) - mc).^2 .* g(:))); end, end
        s.(n{1}) = v; end
end
function C = cornermetric(I, varargin)
    m = 'harris'; if mod(numel(varargin), 2), m = lower(char(varargin{1})); varargin(1) = []; end, o = imoptions_(struct('SensitivityFactor', 0.04, 'FilterCoefficients', fspecial('gaussian', [5 1], 1.5)), varargin); I = imunit_(imgray_(I)); w = o.FilterCoefficients(:); f = @(x) imfilter(imfilter(x, w, 'replicate'), w.', 'replicate');
    A = imfilter(I, [-1 0 1], 'replicate'); B = imfilter(I, [-1 0 1].', 'replicate'); C = f(A .* B); A = f(A.^2); B = f(B.^2);
    if strcmp(m, 'harris'), C = A .* B - C.^2 - o.SensitivityFactor * (A + B).^2; elseif any(strcmp(m, {'minimumeigenvalue', 'mineigen'})), C = (A + B - sqrt((A - B).^2 + 4 * C.^2)) / 2; else, error('images:cornermetric:method', 'The method must be Harris or MinimumEigenvalue.'); end
end
function c = corner(I, varargin)
    m = 'Harris'; n = 200; if ~isempty(varargin) && ~isnumeric(varargin{1}) && any(strcmpi(varargin{1}, {'Harris', 'MinimumEigenvalue'})), m = varargin{1}; varargin(1) = []; end, if ~isempty(varargin) && isnumeric(varargin{1}), n = varargin{1}; varargin(1) = []; end
    o = imoptions_(struct('QualityLevel', 0.01, 'SensitivityFactor', 0.04), varargin); c = peaks2_(cornermetric(I, m, 'SensitivityFactor', o.SensitivityFactor), o.QualityLevel, 1); c = c(1:min(n, end), 1:2);
end
function c = peaks2_(C, q, b)
    % Local maxima as x, y and value, the strongest first; b pixels at the border do not count.
    k = imregionalmax(C) & C > q * max(C(:)) & C > 0; k([1:b, end-b+1:end], :) = false; k(:, [1:b, end-b+1:end]) = false; L = bwlabel(k); [~, i] = unique(L(:), 'first'); i = i(L(i) > 0); [y, x] = ind2sub(size(C), i(:)); c = sortrows([x, y, C(i(:))], -3);
end
function c = imfuse(a, b, varargin)
    m = 'falsecolor'; if mod(numel(varargin), 2), m = lower(char(varargin{1})); varargin(1) = []; end, o = imoptions_(struct('Scaling', 'independent', 'ColorChannels', 'green-magenta'), varargin); s = max([size(a, 1), size(a, 2)], [size(b, 1), size(b, 2)]); a(end+1:s(1), :, :) = 0; a(:, end+1:s(2), :) = 0; b(end+1:s(1), :, :) = 0; b(:, end+1:s(2), :) = 0;
    if strcmp(m, 'montage'), if size(a, 3) < size(b, 3), a = repmat(a, 1, 1, 3); elseif size(b, 3) < size(a, 3), b = repmat(b, 1, 1, 3); end, c = [im2uint8(a), im2uint8(b)]; return, end
    A = imunit_(imgray_(a)); B = imunit_(imgray_(b)); switch lower(o.Scaling), case 'independent', A = mat2gray(A); B = mat2gray(B); case 'joint', l = [min(min(A(:)), min(B(:))), max(max(A(:)), max(B(:)))]; A = mat2gray(A, l); B = mat2gray(B, l); end
    switch m, case 'falsecolor', q = o.ColorChannels; if ~isnumeric(q), if strcmpi(q, 'red-cyan'), q = [1 2 2]; else, q = [2 1 2]; end, end, P = {zeros(s), A, B}; c = cat(3, P{q + 1}); case 'blend', c = (A + B) / 2; case 'diff', c = mat2gray(abs(A - B)); case 'checkerboard', [x, y] = meshgrid(0:s(2)-1, 0:s(1)-1); k = mod(floor(8 * x / s(2)) + floor(8 * y / s(1)), 2) == 0; c = A; c(~k) = B(~k); otherwise, error('images:imfuse:method', 'Unknown method ''%s''.', m); end, c = im2uint8(c);
end
function h = imshowpair(a, b, varargin), q = imshow(imfuse(a, b, varargin{:})); if nargout, h = q; end, end
function b = bwconvhull(a, how)
    if nargin < 2, how = 'union'; end, a = a ~= 0; if strcmpi(how, 'objects'), [L, n] = bwlabel(a); b = false(size(a)); for k = 1:n, b = b | bwconvhull(L == k); end, return, end
    [y, x] = find(a); b = a; if isempty(x), return, end, X = [x - 0.5; x + 0.5; x; x]; Y = [y; y; y - 0.5; y + 0.5]; k = convhull(X, Y); [u, v] = meshgrid(1:size(a, 2), 1:size(a, 1)); b = reshape(inpolygon(u(:), v(:), X(k), Y(k)), size(a));
end
function [L, C] = imsegkmeans(I, k, varargin)
    o = imoptions_(struct('NormalizeInput', true, 'NumAttempts', 3, 'MaxIterations', 100, 'Threshold', 1e-4), varargin); x = double(reshape(I, [], size(I, 3))); y = x; if o.NormalizeInput, y = (x - mean(x)) ./ max(std(x), eps); end, [L, ~] = kmeans(y, k, 'Replicates', o.NumAttempts, 'MaxIter', o.MaxIterations);
    C = zeros(k, size(x, 2)); for i = 1:k, C(i, :) = mean(x(L == i, :), 1); end, C = cast(C, class(I)); L = uint8(reshape(L, size(I, 1), size(I, 2)));
end
function J = demosaic(I, order)
    [r, c] = size(I); if any(mod([r c], 2)) || min(r, c) < 4, error('images:demosaic:size', 'The sizes of the image must be even and at least 4.'); end, p = lower(char(order)); if ~any(strcmp(p, {'rggb', 'bggr', 'gbrg', 'grbg'})), error('images:demosaic:order', 'The order must be rggb, bggr, gbrg or grbg.'); end
    % Missing colours by linear interpolation, corrected by the gradient of the colour that is there.
    x = double(I); g = [0 0 -1 0 0; 0 0 2 0 0; -1 2 4 2 -1; 0 0 2 0 0; 0 0 -1 0 0] / 8; h = [0 0 0.5 0 0; 0 -1 0 -1 0; -1 4 5 4 -1; 0 -1 0 -1 0; 0 0 0.5 0 0] / 8; d = [0 0 -1.5 0 0; 0 2 0 2 0; -1.5 0 6 0 -1.5; 0 2 0 2 0; 0 0 -1.5 0 0] / 8;
    G = imfilter(x, g, 'symmetric'); H = imfilter(x, h, 'symmetric'); V = imfilter(x, h.', 'symmetric'); D = imfilter(x, d, 'symmetric'); [j, i] = meshgrid(1:c, 1:r); at = @(q) reshape(p(2 * mod(i - 1, 2) + mod(j - 1, 2) + 1) == q, r, c); isr = at('r'); isb = at('b'); isg = at('g'); rrow = repmat(any(isr, 2), 1, c); R = x; B = x; Q = x;
    Q(~isg) = G(~isg); R(isg & rrow) = H(isg & rrow); R(isg & ~rrow) = V(isg & ~rrow); R(isb) = D(isb); B(isg & rrow) = V(isg & rrow); B(isg & ~rrow) = H(isg & ~rrow); B(isr) = D(isr); J = cast(cat(3, R, Q, B), class(I));
end

% --- features ---
function p = detectHarrisFeatures(I, varargin), p = cornersof_(I, 'harris', varargin); end
function p = detectMinEigenFeatures(I, varargin), p = cornersof_(I, 'minimumeigenvalue', varargin); end
function p = cornersof_(I, how, v)
    o = imoptions_(struct('MinQuality', 0.01, 'FilterSize', 5, 'ROI', []), v); [I, at] = roi_(I, o.ROI); w = fspecial('gaussian', [o.FilterSize 1], o.FilterSize / 3); C = cornermetric(I, how, 'FilterCoefficients', w); c = peaks2_(C, o.MinQuality, 1); c = refine_(C, c); p = cornerPoints(c(:, 1:2) + at, 'Metric', c(:, 3));
end
function [I, at] = roi_(I, r), at = [0 0]; if ~isempty(r), I = I(r(2):r(2)+r(4)-1, r(1):r(1)+r(3)-1, :); at = r(1:2) - 1; end, end
function c = refine_(C, c)
    % The top of the parabola through the neighbours.
    s = size(C); k = sub2ind(s, c(:, 2), c(:, 1)); q = @(a, b) min(max(0.5 * (a - b) ./ (a - 2 * C(k) + b - realmin), -0.5), 0.5); c(:, 1:2) = c(:, 1:2) + [q(C(k - s(1)), C(k + s(1))), q(C(k - 1), C(k + 1))];
end
function p = detectFASTFeatures(I, varargin)
    o = imoptions_(struct('MinQuality', 0.1, 'MinContrast', 0.2, 'ROI', []), varargin); [I, at] = roi_(I, o.ROI); C = fast_(imunit_(imgray_(I)), o.MinContrast); c = peaks2_(C, o.MinQuality, 3); p = cornerPoints(c(:, 1:2) + at, 'Metric', c(:, 3));
end
function p = points_(p), if isa(p, 'cornerPoints'), p = p.Location; end, p = double(p); if size(p, 2) ~= 2, error('vision:points:invalid', 'Points must be an M-by-2 matrix or a cornerPoints object.'); end, end
function [f, q] = extractFeatures(I, p, varargin)
    o = imoptions_(struct('Method', 'Block', 'BlockSize', 11), varargin); if ~any(strcmpi(o.Method, {'Block', 'Auto'})), error('vision:extractFeatures:method', 'Only the method Block is supported.'); end
    n = o.BlockSize; if mod(n, 2) == 0 || n < 3, error('vision:extractFeatures:size', 'BlockSize must be odd and at least 3.'); end, h = (n - 1) / 2; x = round(points_(p)); I = single(imunit_(imgray_(I))); k = all(x > h, 2) & x(:, 1) <= size(I, 2) - h & x(:, 2) <= size(I, 1) - h;
    [j, i] = meshgrid(-h:h); x = x(k, :); f = zeros(size(x, 1), n * n, 'single'); for m = 1:numel(i), f(:, m) = I(sub2ind(size(I), x(:, 2) + i(m), x(:, 1) + j(m))); end, if isa(p, 'cornerPoints'), q = subset_(p, k); else, q = p(k, :); end
end
function [m, d] = matchFeatures(a, b, varargin)
    o = imoptions_(struct('Method', 'Exhaustive', 'MatchThreshold', 1, 'MaxRatio', 0.6, 'Metric', 'SSD', 'Unique', false), varargin); a = double(a); b = double(b); if size(a, 2) ~= size(b, 2), error('vision:matchFeatures:size', 'Both sets of features must have the same length.'); end, if isempty(a) || isempty(b), m = zeros(0, 2, 'uint32'); d = zeros(0, 1); return, end
    a = a ./ max(sqrt(sum(a.^2, 2)), eps); b = b ./ max(sqrt(sum(b.^2, 2)), eps);
    switch lower(o.Metric), case 'ssd', D = max(sum(a.^2, 2) + sum(b.^2, 2).' - 2 * a * b.', 0); top = 4; case 'sad', D = pdist2(a, b, 'cityblock'); top = 2 * sqrt(size(a, 2)); otherwise, error('vision:matchFeatures:metric', 'The metric must be SSD or SAD.'); end
    [s, j] = sort(D, 2); i = (1:size(a, 1)).'; j = j(:, 1); d = s(:, 1); k = d <= o.MatchThreshold / 100 * top; if size(s, 2) > 1, r = s(:, 1) ./ max(s(:, 2), 1e-6); if o.MaxRatio < 1, k = k & (r <= o.MaxRatio); end, end
    if o.Unique, [~, r] = min(D, [], 1); k = k & r(j).' == i; end, m = uint32([i(k), j(k)]); d = d(k);
end
function [f, v] = extractHOGFeatures(I, varargin)
    o = imoptions_(struct('CellSize', [8 8], 'BlockSize', [2 2], 'BlockOverlap', [], 'NumBins', 9, 'UseSignedOrientation', false), varargin); I = double(I); c = o.CellSize; b = o.BlockSize; q = o.BlockOverlap; if isempty(q), q = ceil(b / 2); end, nb = o.NumBins; s = [size(I, 1), size(I, 2)]; n = floor(s ./ c);
    g = 0; for k = 1:size(I, 3), x = conv2(padarray(I(:, :, k), [0 1], 'replicate'), [1 0 -1], 'valid'); y = conv2(padarray(I(:, :, k), [1 0], 'replicate'), [1; 0; -1], 'valid'); m = hypot(x, y); if k == 1, g = m; gx = x; gy = y; else, w = m > g; g(w) = m(w); gx(w) = x(w); gy(w) = y(w); end, end
    span = 180; if o.UseSignedOrientation, span = 360; end, a = mod(atan2d(-gy, gx), span); w = span / nb; st = b - q; m = floor((n - b) ./ st) + 1; if any(m < 1), error('vision:hog:small', 'The image is smaller than one block.'); end, p = b .* c; [u, z] = meshgrid(1:p(2), 1:p(1)); G = exp(-((u - (p(2) + 1) / 2).^2 + (z - (p(1) + 1) / 2).^2) / (2 * (min(p) / 2)^2));
    f = zeros(b(1) * b(2) * nb, m(1), m(2)); B = a / w - 0.5; b0 = floor(B); wb = B - b0; cy = (z - 0.5) / c(1) - 0.5; cx = (u - 0.5) / c(2) - 0.5; y0 = floor(cy); x0 = floor(cx); wy = cy - y0; wx = cx - x0;
    for i = 1:m(1), for j = 1:m(2)
        r = (i - 1) * st(1) * c(1) + (1:p(1)); t = (j - 1) * st(2) * c(2) + (1:p(2)); e = g(r, t) .* G; h = zeros(nb, b(1), b(2));
        for dy = 0:1, for dx = 0:1, for db = 0:1
            yy = y0 + dy; xx = x0 + dx; bb = mod(b0(r, t) + db, nb); W = e .* abs(1 - dy - wy) .* abs(1 - dx - wx) .* abs(1 - db - wb(r, t)); k = yy >= 0 & yy < b(1) & xx >= 0 & xx < b(2); h = h + reshape(accumarray(bb(k) + 1 + nb * yy(k) + nb * b(1) * xx(k), W(k), [numel(h) 1]), size(h));
        end, end, end
        h = h(:) / sqrt(sum(h(:).^2) + eps); h = min(h, 0.2); f(:, i, j) = h / sqrt(sum(h.^2) + eps);
    end, end
    f = single(f(:).'); v = struct('CellSize', c, 'BlockSize', b, 'NumBins', nb);
end
function varargout = estimateGeometricTransform2D(a, b, kind, varargin)
    [T, k, s] = msac_(points_(a), points_(b), lower(char(kind)), varargin); if strcmpi(kind, 'projective'), t = projective2d(T); else, t = affine2d(T); end, if nargout < 3 && s, error('vision:points:notEnoughMatchedPts', 'There are not enough matching points.'); end, varargout = {t, k, int32(s)};
end
function varargout = estgeotform2d(a, b, kind, varargin)
    [T, k, s] = msac_(points_(a), points_(b), lower(char(kind)), varargin); if s, t = affinetform2d; else, switch lower(char(kind)), case 'projective', t = projtform2d(T.'); case 'rigid', t = rigidtform2d(T.'); case 'similarity', t = simtform2d(T.'); otherwise, t = affinetform2d(T.'); end, end
    if nargout < 3 && s, error('vision:points:notEnoughMatchedPts', 'There are not enough matching points.'); end, varargout = {t, k, int32(s)};
end
function [T, in, status] = msac_(a, b, kind, v)
    o = imoptions_(struct('MaxNumTrials', 1000, 'Confidence', 99, 'MaxDistance', 1.5), v); need = struct('rigid', 2, 'similarity', 2, 'affine', 3, 'projective', 4); if ~isfield(need, kind), error('vision:transform:kind', 'The transformation must be rigid, similarity, affine or projective.'); end
    n = size(a, 1); m = need.(kind); T = eye(3); in = false(n, 1); status = 1; if size(b, 1) ~= n, error('vision:points:size', 'Both lists of points must have the same length.'); end, if n < m, return, end, best = Inf; N = o.MaxNumTrials; i = 0; w = warning('off', 'all');
    while i < N
        i = i + 1; p = randperm(n, m); try, M = geofit_(a(p, :), b(p, :), kind); catch, continue, end, if any(~isfinite(M(:))), continue, end, [x, y] = geoapply_(M, a(:, 1), a(:, 2)); d = hypot(x - b(:, 1), y - b(:, 2)); c = sum(min(d, o.MaxDistance));
        if c < best, best = c; in = d < o.MaxDistance; e = nnz(in) / n; if e >= 1, break, end, N = min(N, ceil(log(1 - o.Confidence / 100) / log(1 - e ^ m))); end
    end
    warning(w); if nnz(in) < m, in(:) = false; status = 2; return, end, T = geofit_(a(in, :), b(in, :), kind); status = 0;
end
% --- boxes, tracks ---
function r = bboxOverlapRatio(a, b, how)
    if nargin < 3, how = 'Union'; end, a = double(a); b = double(b); w = max(min(a(:, 1) + a(:, 3), (b(:, 1) + b(:, 3)).') - max(a(:, 1), b(:, 1).'), 0); h = max(min(a(:, 2) + a(:, 4), (b(:, 2) + b(:, 4)).') - max(a(:, 2), b(:, 2).'), 0); i = w .* h; A = a(:, 3) .* a(:, 4); B = (b(:, 3) .* b(:, 4)).'; if strcmpi(how, 'Min'), r = i ./ min(A, B); else, r = i ./ (A + B - i); end
end
function [b, s, i] = selectStrongestBbox(b, s, varargin)
    o = imoptions_(struct('RatioType', 'Union', 'OverlapThreshold', 0.5, 'NumStrongest', Inf), varargin); [~, k] = sort(s(:), 'descend'); i = []; while ~isempty(k) && numel(i) < o.NumStrongest, i(end+1, 1) = k(1); r = bboxOverlapRatio(b(k(1), :), b(k, :), o.RatioType); k = k(r(:) <= o.OverlapThreshold); end, b = b(i, :); s = s(i);
end
function p = bbox2points(b), n = size(b, 1); b = double(b); p = zeros(4, 2, n); for k = 1:n, q = b(k, :); p(:, :, k) = [q(1) q(2); q(1)+q(3) q(2); q(1)+q(3) q(2)+q(4); q(1) q(2)+q(4)]; end, end
function [M, ur, uc] = matchpairs(C, cu, goal)
    if nargin > 2 && strcmpi(goal, 'max'), C = -C; cu = -cu; end, C = double(C); [m, n] = size(C); if any(isnan(C(:))), error('MATLAB:matchpairs:NaN', 'Costs must not be NaN.'); end
    big = max([reshape(abs(C(isfinite(C))), [], 1); abs(cu); 1]) * 1e3 * (m + n); A = [C, inf(m); inf(n), zeros(n, m)]; A(sub2ind(size(A), 1:m, n + (1:m))) = cu; A(sub2ind(size(A), m + (1:n), 1:n)) = cu; A(~isfinite(A)) = big; c = hungarian_(A); r = (1:m).'; c = c(1:m); c = c(:); k = c <= n; M = [r(k), c(k)]; M = sortrows(M, 2); ur = setdiff(r, M(:, 1)); uc = setdiff((1:n).', M(:, 2)); ur = ur(:); uc = uc(:);
end
function [a, t, d] = assignDetectionsToTracks(C, u, v), if nargin > 2, s = (mean(double(u(:))) + mean(double(v(:)))) / 2; else, s = mean(double(u(:))); end, [a, t, d] = matchpairs(C, s); a = uint32(a); t = uint32(t); d = uint32(d); end
function k = configureKalmanFilter(model, z, P, Q, R)
    z = double(z(:)); d = numel(z); switch lower(char(model)), case 'constantvelocity', a = [1 1; 0 1]; m = 2; case 'constantacceleration', a = [1 1 0.5; 0 1 1; 0 0 1]; m = 3; otherwise, error('vision:kalman:model', 'The model must be ConstantVelocity or ConstantAcceleration.'); end
    if numel(P) ~= m || numel(Q) ~= m, error('vision:kalman:size', 'The model needs %d variances.', m); end, h = zeros(1, m); h(1) = 1; x = kron(z, [1; zeros(m - 1, 1)]); k = vision.KalmanFilter(kron(eye(d), a), kron(eye(d), h), 'State', x, 'StateCovariance', kron(eye(d), diag(P)), 'ProcessNoise', kron(eye(d), diag(Q)), 'MeasurementNoise', R * eye(d));
end
% --- several views ---
function [F, in] = estimateFundamentalMatrix(a, b, varargin)
    o = imoptions_(struct('Method', 'Norm8Point', 'NumTrials', 500, 'DistanceThreshold', 0.01), varargin); a = points_(a); b = points_(b); n = size(a, 1); if n < 8 || size(b, 1) ~= n, error('vision:points:notEnoughMatchedPts', 'At least 8 pairs of points are needed.'); end, in = true(n, 1);
    if ~strcmpi(o.Method, 'Norm8Point'), if ~any(strcmpi(o.Method, {'RANSAC', 'MSAC'})), error('vision:fundamental:method', 'The method must be Norm8Point, RANSAC or MSAC.'); end, best = Inf; for i = 1:o.NumTrials, p = randperm(n, 8); d = sampson_(eight_(a(p, :), b(p, :)), a, b); c = sum(min(d, o.DistanceThreshold)); if c < best, best = c; in = d <= o.DistanceThreshold; end, end, if nnz(in) < 8, in(:) = true; end, end
    F = eight_(a(in, :), b(in, :));
end
function F = eight_(a, b), [p, A] = middle_(a); [q, B] = middle_(b); o = ones(size(p, 1), 1); [~, ~, V] = svd([q(:, 1) .* p, q(:, 1), q(:, 2) .* p, q(:, 2), p, o]); F = reshape(V(:, 9), 3, 3).'; [U, S, V] = svd(F); S(3, 3) = 0; F = B * (U * S * V.') * A.'; F = F / norm(F, 'fro'); if F(3, 3) < 0, F = -F; end, end
function d = sampson_(F, a, b), o = ones(size(a, 1), 1); a = [a, o]; b = [b, o]; u = a * F.'; v = b * F; d = sum(b .* u, 2).^2 ./ (u(:, 1).^2 + u(:, 2).^2 + v(:, 1).^2 + v(:, 2).^2); end
function l = epipolarLine(F, p), p = points_(p); l = [p, ones(size(p, 1), 1)] * F.'; l = l ./ hypot(l(:, 1), l(:, 2)); end
function [X, e] = triangulate(a, b, P, Q)
    if isa(P, 'cameraIntrinsics') || size(P, 1) == 4, P = P.'; Q = Q.'; end, a = points_(a); b = points_(b); n = size(a, 1); X = zeros(n, 3); for k = 1:n, [~, ~, V] = svd([a(k, 1) * P(3, :) - P(1, :); a(k, 2) * P(3, :) - P(2, :); b(k, 1) * Q(3, :) - Q(1, :); b(k, 2) * Q(3, :) - Q(2, :)]); X(k, :) = V(1:3, 4).' / V(4, 4); end
    p = @(P) (P(1:2, :) * [X, ones(n, 1)].' ./ (P(3, :) * [X, ones(n, 1)].')).'; e = (hypotrows_(p(P) - a) + hypotrows_(p(Q) - b)) / 2;
end
function d = hypotrows_(x), d = sqrt(sum(x.^2, 2)); end
function d = disparityBM(a, b, varargin)
    o = imoptions_(struct('DisparityRange', [0 64], 'BlockSize', 15, 'ContrastThreshold', 0.5, 'UniquenessThreshold', 15, 'DistanceThreshold', []), varargin); r = o.DisparityRange; if numel(r) ~= 2 || mod(diff(r), 16) || diff(r) <= 0, error('vision:disparity:range', 'DisparityRange must be two numbers whose difference is a multiple of 16.'); end
    if mod(o.BlockSize, 2) == 0 || o.BlockSize < 5, error('vision:disparity:block', 'BlockSize must be odd and at least 5.'); end, a = double(im2uint8(imgray_(a))); b = double(im2uint8(imgray_(b))); if ~isequal(size(a), size(b)), error('vision:disparity:size', 'Both images must have the same size.'); end, d = single(disparity_(a, b, r(1), r(2), o.BlockSize, o.UniquenessThreshold));
end
function [J, o] = undistortImage(I, c, varargin)
    [u, v] = meshgrid(1:size(I, 2), 1:size(I, 1)); f = c.FocalLength; p = c.PrincipalPoint; [x, y] = distort_(c, (u - p(1)) / f(1), (v - p(2)) / f(2)); J = sample_(I, x * f(1) + p(1), y * f(2) + p(2), 'bilinear', 0); o = c;
end
function [x, y] = distort_(c, x, y), k = c.RadialDistortion; k(end+1:3) = 0; t = c.TangentialDistortion; r = x.^2 + y.^2; q = 1 + k(1) * r + k(2) * r.^2 + k(3) * r.^3; a = x .* q + 2 * t(1) * x .* y + t(2) * (r + 2 * x.^2); y = y .* q + t(1) * (r + 2 * y.^2) + 2 * t(2) * x .* y; x = a; end
function p = undistortPoints(p, c)
    q = points_(p); f = c.FocalLength; o = c.PrincipalPoint; u = (q(:, 1) - o(1)) / f(1); v = (q(:, 2) - o(2)) / f(2); x = u; y = v; for i = 1:100, [a, b] = distort_(c, x, y); x = x - (a - u); y = y - (b - v); if max(abs([a - u; b - v])) < 1e-13, break, end, end, p = [x * f(1) + o(1), y * f(2) + o(2)];
end
% --- motion ---
function f = estimateFlow(o, I), f = flow_(o, I); end
function [u, v] = hornschunck_(a, b, s, n, tol)
    ex = conv2(pad1_(a + b), [1 -1; 1 -1] / 4, 'valid'); ey = conv2(pad1_(a + b), [1 1; -1 -1] / 4, 'valid'); et = conv2(pad1_(b - a), ones(2) / 4, 'valid'); u = zeros(size(a)); v = u; w = [1 2 1; 2 0 2; 1 2 1] / 12; d = s + ex.^2 + ey.^2;
    for i = 1:n, p = imfilter(u, w, 'replicate'); q = imfilter(v, w, 'replicate'); r = (ex .* p + ey .* q + et) ./ d; e = u; u = p - ex .* r; v = q - ey .* r; if tol > 0 && max(abs(u(:) - e(:))) < tol, break, end, end
end
function a = pad1_(a), a = a([1:end end], [1:end end]); end
function [u, v] = lucaskanade_(a, b, t)
    k = [-1 8 0 -8 1] / 12; m = (a + b) / 2; x = conv2(padarray(m, [0 2], 'replicate'), k, 'valid'); y = conv2(padarray(m, [2 0], 'replicate'), k.', 'valid'); z = b - a; w = [1 4 6 4 1] / 16; f = @(q) imfilter(imfilter(q, w, 'replicate'), w.', 'replicate'); A = f(x.^2); B = f(x .* y); C = f(y.^2); D = f(x .* z); E = f(y .* z);
    r = sqrt((A - C).^2 / 4 + B.^2); l1 = (A + C) / 2 + r; l2 = (A + C) / 2 - r; q = A .* C - B.^2; u = zeros(size(a)); v = u; k = l2 >= t & q > 0; u(k) = -(C(k) .* D(k) - B(k) .* E(k)) ./ q(k); v(k) = -(A(k) .* E(k) - B(k) .* D(k)) ./ q(k);
    k = l1 >= t & ~k; s = max(l1 .* (B.^2 + (l1 - A).^2), realmin); g = B .* D + (l1 - A) .* E; n = abs(B) < 1e-12 & abs(l1 - A) < 1e-12; h = -g ./ s; u(k & ~n) = h(k & ~n) .* B(k & ~n); p = l1 - A; v(k & ~n) = h(k & ~n) .* p(k & ~n); u(k & n) = -D(k & n) ./ l1(k & n);
end
function v = blockmotion_(a, b, n, r, how)
    % Motion of blocks from a to b: rows, columns and [horizontal, vertical].
    n = double(n); r = double(r); if isscalar(n), n = [n n]; end, if isscalar(r), r = [r r]; end, v = blockmatch_(double(a), double(b), n(1), n(2), r(1), r(2), strcmpi(how, 'Mean absolute difference (MAD)'));
end
% --- drawing on images ---
function [c, I] = drawcolor_(I, c, n)
    if size(I, 3) == 1 && ~(isnumeric(c) && isscalar(c)), I = repmat(I, 1, 1, 3); end, r = getrangefromclass(I); if ischar(c) || isstring(c) || iscell(c), c = cellstr(c); q = zeros(numel(c), 3); for k = 1:numel(c), q(k, :) = rgbname_(c{k}) * r(2); end, c = q; end, c = double(c); if size(c, 1) == 1, c = repmat(c, n, 1); end
    if size(c, 1) ~= n || size(c, 2) ~= size(I, 3), error('vision:draw:color', 'Give one colour, or one for every shape.'); end
end
function J = insertShape(I, shape, p, varargin)
    o = imoptions_(struct('Color', 'yellow', 'ShapeColor', [], 'LineWidth', 1, 'Opacity', 0.6, 'SmoothEdges', true), varargin); if ~isempty(o.ShapeColor), o.Color = o.ShapeColor; end, s = lower(regexprep(char(shape), '^fill(ed)?-?', 'filled-', 'ignorecase')); full = strncmp(s, 'filled-', 7); s = regexprep(s, '^filled-', ''); if ~iscell(p), if strcmp(s, 'projected-cuboid') || ~any(strcmp(s, {'rectangle', 'circle', 'line', 'polygon', 'ellipse'})), error('vision:insertShape:shape', 'Unknown shape ''%s''.', char(shape)); end, p = num2cell(double(p), 2); end
    J = I; [c, J] = drawcolor_(J, o.Color, numel(p)); [x, y] = meshgrid(1:size(I, 2), 1:size(I, 1)); w = max(o.LineWidth, 1) / 2;
    for k = 1:numel(p), q = double(p{k}); if size(q, 2) == 2 && size(q, 1) > 1, q = reshape(q.', 1, []); end
        switch s
            case 'rectangle', q = [q(1) q(2) q(1)+q(3) q(2) q(1)+q(3) q(2)+q(4) q(1) q(2)+q(4)]; m = polymask_(x, y, q, true, full, w);
            case 'circle', d = hypot(x - q(1), y - q(2)); if full, m = d <= q(3) + 0.5; else, m = abs(d - q(3)) <= max(w, 0.5); end
            case 'ellipse', a = q(5:end); if isempty(a), a = 0; end, u = (x - q(1)) * cosd(a) + (y - q(2)) * sind(a); v = -(x - q(1)) * sind(a) + (y - q(2)) * cosd(a); d = hypot(u / q(3), v / q(4)); if full, m = d <= 1; else, m = abs(d - 1) * min(q(3), q(4)) <= max(w, 0.5); end
            case 'line', m = polymask_(x, y, q, false, false, w);
            case 'polygon', m = polymask_(x, y, q, true, full, w);
        end
        a = 1; if full, a = o.Opacity; end, J = blend_(J, m, c(k, :), a);
    end
end
function m = polymask_(x, y, q, shut, full, w)
    X = q(1:2:end); Y = q(2:2:end); if shut, X(end+1) = X(1); Y(end+1) = Y(1); end, if full, m = reshape(inpolygon(x(:), y(:), X, Y), size(x)); return, end, m = false(size(x));
    for i = 1:numel(X) - 1, a = [X(i), Y(i)]; d = [X(i+1), Y(i+1)] - a; t = min(max(((x - a(1)) * d(1) + (y - a(2)) * d(2)) / max(d * d.', realmin), 0), 1); m = m | hypot(x - a(1) - t * d(1), y - a(2) - t * d(2)) <= max(w, 0.5 + 1e-9); end
end
function J = blend_(J, m, c, a), for k = 1:size(J, 3), p = J(:, :, k); p(m) = cast(double(p(m)) * (1 - a) + a * c(k), class(J)); J(:, :, k) = p; end, end
function J = insertMarker(I, p, varargin)
    s = 'plus'; if mod(numel(varargin), 2), s = char(varargin{1}); varargin(1) = []; end, o = imoptions_(struct('Size', 3, 'Color', 'green', 'MarkerColor', []), varargin); if ~isempty(o.MarkerColor), o.Color = o.MarkerColor; end, p = points_(p); [c, J] = drawcolor_(I, o.Color, size(p, 1)); n = o.Size; [u, v] = meshgrid(-n:n);
    switch lower(s), case {'plus', '+'}, m = u == 0 | v == 0; case {'x-mark', 'x'}, m = abs(u) == abs(v); case {'star', '*'}, m = u == 0 | v == 0 | abs(u) == abs(v); case {'circle', 'o'}, m = abs(hypot(u, v) - n) < 0.5; case {'square', 's'}, m = max(abs(u), abs(v)) == n; otherwise, error('vision:insertMarker:marker', 'Unknown marker ''%s''.', s); end
    [i, j] = find(m); for k = 1:size(p, 1), y = round(p(k, 2)) + i - n - 1; x = round(p(k, 1)) + j - n - 1; q = x >= 1 & y >= 1 & x <= size(J, 2) & y <= size(J, 1); w = false(size(J, 1), size(J, 2)); w(sub2ind(size(w), y(q), x(q))) = true; J = blend_(J, w, c(k, :), 1); end
end
function J = insertText(I, p, t, varargin)
    o = imoptions_(struct('Font', '', 'FontSize', 12, 'TextColor', 'black', 'FontColor', [], 'BoxColor', 'yellow', 'TextBoxColor', [], 'BoxOpacity', 0.6, 'AnchorPoint', 'LeftTop'), varargin); if ~isempty(o.FontColor), o.TextColor = o.FontColor; end, if ~isempty(o.TextBoxColor), o.BoxColor = o.TextBoxColor; end
    if isnumeric(t), t = arrayfun(@(v) num2str(v), t(:), 'UniformOutput', false); else, t = cellstr(t); end, p = double(p); n = max(size(p, 1), numel(t)); if isscalar(t), t = repmat(t, n, 1); end, if size(p, 1) == 1, p = repmat(p, n, 1); end, if numel(t) ~= size(p, 1), error('vision:insertText:size', 'Give one text for every position.'); end, [c, J] = drawcolor_(I, o.TextColor, n); [b, J] = drawcolor_(J, o.BoxColor, n); z = max(round(o.FontSize / 9), 1);
    for k = 1:n, g = kron(padarray(glyphs_(t{k}), [1 1]), ones(z)) > 0; s = size(g); x = round(p(k, 1)); y = round(p(k, 2)); a = lower(char(o.AnchorPoint)); if contains(a, 'right'), x = x - s(2); elseif strncmp(a, 'center', 6), x = x - floor(s(2) / 2); end, if contains(a, 'bottom'), y = y - s(1); elseif endsWith(a, 'center'), y = y - floor(s(1) / 2); end
        i = max(1 - y + 1, 1):min(size(J, 1) - y + 1, s(1)); j = max(1 - x + 1, 1):min(size(J, 2) - x + 1, s(2)); if isempty(i) || isempty(j), continue, end, w = false(size(J, 1), size(J, 2)); w(y + i - 1, x + j - 1) = true; J = blend_(J, w, b(k, :), o.BoxOpacity); w(y + i - 1, x + j - 1) = g(i, j); J = blend_(J, w, c(k, :), 1); end
end
function J = insertObjectAnnotation(I, shape, p, label, varargin)
    o = imoptions_(struct('Color', 'yellow', 'AnnotationColor', [], 'TextColor', 'black', 'LineWidth', 1, 'FontSize', 12, 'TextBoxOpacity', 0.6), varargin); if ~isempty(o.AnnotationColor), o.Color = o.AnnotationColor; end, J = insertShape(I, shape, p, 'Color', o.Color, 'LineWidth', o.LineWidth); q = double(p(:, 1:2)); if strcmpi(shape, 'circle'), q = q - double(p(:, 3)) * [0 1]; end, J = insertText(J, q, label, 'AnchorPoint', 'LeftBottom', 'BoxColor', o.Color, 'TextColor', o.TextColor, 'FontSize', o.FontSize, 'BoxOpacity', o.TextBoxOpacity);
end
function videoshow_(I, name)
    h = findobj('Type', 'figure', 'Name', name); if isempty(h), figure('Name', name, 'NumberTitle', 'off'); else, figure(h(1)); end, imshow(I); drawnow;
end
% --- for blocks ---
function a = imagefile_(f), [a, m] = imread(f); if ~isempty(m), a = im2uint8(ind2rgb(a, m)); end, end
function v = videoload_(v)
    if ischar(v), [a, m] = imread(v, 'Frames', 'all'); if isempty(m), v = a; else, v = zeros(size(a, 1), size(a, 2), 3, size(a, 4), 'uint8'); for k = 1:size(a, 4), v(:, :, :, k) = im2uint8(ind2rgb(a(:, :, 1, k), m)); end, end, return, end
    if ndims(v) > 4 || ndims(v) == 4 && size(v, 3) ~= 3 && size(v, 3) ~= 1, error('A video is an array of rows by columns by frames, or by 3 by frames.'); end, if ndims(v) < 4, v = reshape(v, size(v, 1), size(v, 2), 1, []); end
end
function videosave_(v, f, r)
    if isempty(regexp(f, '\.gif$', 'once', 'ignorecase')), error('images:video:format', 'Videos are written as animated GIF files; the file name must end in .gif.'); end, if islogical(v) || isfloat(v), v = im2uint8(double(v)); end
    for k = 1:size(v, 4), a = v(:, :, :, k); if size(a, 3) == 3, [x, m] = quantized_(a); else, x = im2uint8(a); m = gray(256); end, if k == 1, imwrite(x, m, f, 'LoopCount', Inf, 'DelayTime', 1 / r); else, imwrite(x, m, f, 'WriteMode', 'append', 'DelayTime', 1 / r); end, end
end
function [x, m] = quantized_(a)
    % Six levels of red and blue, seven of green.
    a = double(im2uint8(a)); q = @(c, n) round(a(:, :, c) / 255 * (n - 1)); x = uint8(q(1, 6) * 42 + q(2, 7) * 6 + q(3, 6)); [b, g, r] = ndgrid((0:5) / 5, (0:6) / 6, (0:5) / 5); m = [r(:), g(:), b(:)];
end
function b = contrast_(a, r, o), r = double(r); x = (double(a) - r(1)) / max(r(2) - r(1), realmin); b = cast(o(1) + (o(2) - o(1)) * min(max(x, 0), 1), 'like', a); end
function r = outliers_(u, s), v = sort(double(u(:))); n = numel(v); s = s .* [1 1]; r = [v(min(floor(n * s(1) / 100) + 1, n)), v(max(n - floor(n * s(2) / 100), 1))]; end
function [b, t] = autothreshold_(u, s, above), r = getrangefromclass(u); t = graythresh(u) * s * r(2); b = u > t; if ~above, b = ~b; end, end
function b = pyramid_(a, n, up)
    w = [1 4 6 4 1] / 16; b = double(a); for k = 1:n, if up, c = zeros(size(b, 1) * 2 - 1, size(b, 2) * 2 - 1, size(b, 3)); c(1:2:end, 1:2:end, :) = b; b = 4 * imfilter(imfilter(c, w), w.'); m = 4 * imfilter(imfilter(double(mod((1:size(c, 1)).', 2) & mod(1:size(c, 2), 2)), w), w.'); b = b ./ m; else, b = imfilter(imfilter(b, w, 'replicate'), w.', 'replicate'); b = b(1:2:end, 1:2:end, :); end, end, if ~islogical(a), b = cast(b, class(a)); end
end
function [a, c, b, k] = blobs_(u, lo, hi, n, conn, inside)
    u = u ~= 0; if inside, u = imclearborder(u, conn); end, [L, m] = bwlabel(u, conn); a = -ones(n, 1); c = -ones(n, 2); b = -ones(n, 4); k = 0; if m == 0, return, end, p = regionprops(L, 'Area', 'Centroid', 'BoundingBox');
    for i = 1:m, if p(i).Area >= lo && p(i).Area <= hi && k < n, k = k + 1; a(k) = p(i).Area; c(k, :) = p(i).Centroid; b(k, :) = p(i).BoundingBox + [0.5 0.5 0 0]; end, end
end
function b = shifted_(u, d, how), b = imtranslate(u, [d(2), d(1)], how); end
function b = warped_(u, t, how), if any(~isfinite(t(:))) || abs(det(reshape(t, 3, 3))) < 1e-12, b = u; b(:) = 0; return, end, b = imwarp(u, projective2d(double(t).'), how, 'OutputView', imref2d([size(u, 1), size(u, 2)])); end
function [p, k] = localmaxima_(u, n, s, t), p = -ones(n, 2); k = 0; u = double(u); h = floor(s .* [1 1] / 2); while k < n, [v, i] = max(u(:)); if ~(v >= t), break, end, k = k + 1; [r, c] = ind2sub(size(u), i); p(k, :) = [r, c]; u(max(r - h(1), 1):min(r + h(1), end), max(c - h(2), 1):min(c + h(2), end)) = -Inf; end, end
function [v, p] = extreme2_(u, top), if top, [v, k] = max(u(:)); else, [v, k] = min(u(:)); end, [r, c] = ind2sub(size(u), k); p = [r; c]; end
function [p, k] = corners_(u, n, q, c, how)
    p = -ones(n, 2); k = 0; if max(u(:)) == min(u(:)), return, end, switch how, case 'H', f = detectHarrisFeatures(u, 'MinQuality', q); case 'M', f = detectMinEigenFeatures(u, 'MinQuality', q); otherwise, f = detectFASTFeatures(u, 'MinQuality', q, 'MinContrast', c); end, k = min(n, f.Count); p(1:k, :) = double(f.Location(1:k, :));
end
function m = motion_(u, v, n, r, c), m = blockmotion_(imunit_(u), imunit_(v), n, r, c); m = complex(m(:, :, 1), m(:, :, 2)); end
function [p, m] = template_(u, t, how)
    u = double(u); t = double(t); h = size(t); if any(size(u) < h), error('The template is larger than the image.'); end
    switch how(8)
        case 's', S = conv2(u.^2, ones(h), 'valid') - 2 * conv2(u, rot90(t, 2), 'valid') + sum(t(:).^2); [m, k] = min(S(:));
        case 'a', S = zeros(size(u) - h + 1); for j = 1:h(2), for i = 1:h(1), S = S + abs(u(i:end-h(1)+i, j:end-h(2)+j) - t(i, j)); end, end, [m, k] = min(S(:));
        otherwise, if max(t(:)) == min(t(:)), p = [1; 1]; m = 0; return, end, S = normxcorr2(t, u); S = S(h(1):end-h(1)+1, h(2):end-h(2)+1); [m, k] = max(S(:));
    end
    [r, c] = ind2sub(size(S), k); p = [c; r] + floor((h([2 1]).' - 1) / 2);
end
function J = drawrows_(I, p, shape, c, o, w), p = double(p); if size(p, 2) == 1, p = p.'; end, k = all(isfinite(p), 2); if contains(shape, 'rectangle'), k = k & p(:, 3) > 0; elseif contains(shape, 'circle'), k = k & p(:, 3) > 0; else, k = k & any(p > 0, 2); end, J = I; if any(k), J = insertShape(I, shape, p(k, :), 'Color', c, 'Opacity', o, 'LineWidth', w); elseif ~isscalar(c) && size(I, 3) == 1, J = repmat(I, 1, 1, 3); end, end
function J = drawmarks_(I, p, shape, s, c), p = double(p); if size(p, 2) == 1, p = p.'; end, k = all(isfinite(p) & p > 0, 2); J = I; if any(k), J = insertMarker(I, p(k, :), shape, 'Size', s, 'Color', c); elseif ~isscalar(c) && size(I, 3) == 1, J = repmat(I, 1, 1, 3); end, end
function b = masked_(u, v, m), m = repmat(m ~= 0, 1, 1, size(u, 3)); b = u; b(m) = v(m); end
function b = highlight_(u, m, c), b = drawrows_(u, zeros(0, 4), 'rectangle', c, 1, 1); [c, b] = drawcolor_(b, c, 1); b = blend_(b, m ~= 0, c, 1); end
function c = xcorr2(a, b), if nargin < 2, b = a; end, c = conv2(double(a), rot90(conj(double(b)), 2)); end
