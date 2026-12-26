% Aerospace: atmosphere, gravity, coordinates, attitude, flight parameters, gas dynamics, orbits and units.
function aerosize_(x, k, what)
    if ~isnumeric(x) || ~isreal(x) || ~ismatrix(x) || size(x, 2) ~= k, error('aero:input:Size', '%s must be a real M-by-%d array.', what, k); end
end
function aeroreal_(varargin)
    for k = 1:nargin
        if ~isnumeric(varargin{k}) || ~isreal(varargin{k}) || isempty(varargin{k}), error('aero:input:Type', 'The inputs must be real numbers.'); end
    end
end
function varargout = aerorows_(varargin)
    % Arrays with as many rows each; one row stands for all.
    n = max(cellfun(@(x) size(x, 1), varargin));
    for k = 1:nargin
        x = varargin{k};
        if size(x, 1) == 1 && n > 1, x = repmat(x, n, 1); end
        if size(x, 1) ~= n, error('aero:input:Size', 'The inputs must have the same number of rows, or one.'); end
        varargout{k} = x;
    end
end

% ---- atmosphere ----
function [t, a, p, rho, nu, mu] = atmosisa(h)
    % Heights outside of 0 to 20000 m count as these limits.
    aeroreal_(h); h = min(max(double(h), 0), 20000); g = 9.80665; r = 287.0531; l = 0.0065;
    t = 288.15 - l * min(h, 11000); q = t / 288.15; e = exp(g ./ (r * t) .* min(11000 - h, 0));
    a = sqrt(1.4 * r * t); p = 101325 * q .^ (g / (l * r)) .* e; rho = 1.225 * q .^ (g / (l * r) - 1) .* e;
    [nu, mu] = airvisc_(t, rho);
end
function [nu, mu] = airvisc_(t, rho)
    mu = 1.458e-6 * t .^ 1.5 ./ (t + 110.4); nu = mu ./ rho;
end
function [t, a, p, rho, nu, mu] = atmoscoesa(h, action)
    % U.S. Standard Atmosphere 1976 below 84852 m of geopotential height.
    aeroreal_(h); if nargin < 2, action = 'Warning'; end
    if ~any(strcmpi(action, {'None', 'Warning', 'Error'})), error('aero:atmoscoesa:Action', 'The action must be ''None'', ''Warning'' or ''Error''.'); end
    if any(h(:) < 0 | h(:) > 84852) && ~strcmpi(action, 'None')
        s = 'A height is outside of 0 to 84852 m.';
        if strcmpi(action, 'Error'), error('aero:atmoscoesa:Range', '%s', s); else, warning('aero:atmoscoesa:Range', '%s', s); end
    end
    h = double(h); r = 8314.32 / 28.9644; g = 9.80665;
    b = [0 11000 20000 32000 47000 51000 71000]; l = [-6.5 0 1 2.8 0 -2.8 -2] / 1000;
    tb = 288.15; pb = 101325; t = NaN(size(h)); p = t;
    for k = 1:7
        i = (h >= b(k) | k == 1) & (k == 7 | h < b(min(k + 1, 7)));
        t(i) = tb + l(k) * (h(i) - b(k));
        if l(k) == 0, f = @(t, d) exp(-g * d / (r * tb)); else, f = @(t, d) (t / tb) .^ (-g / (r * l(k))); end
        p(i) = pb * f(t(i), h(i) - b(k));
        if k < 7, d = b(k + 1) - b(k); tn = tb + l(k) * d; pb = pb * f(tn, d); tb = tn; end
    end
    rho = p ./ (r * t); a = sqrt(1.4 * r * t); [nu, mu] = airvisc_(t, rho);
end

% ---- gravity ----
function [g, gn] = gravitywgs84(h, lat, lon, method)
    % Normal gravity in m/s^2, downwards, and for the exact method its part to the north.
    if nargin < 3, lon = 0; end
    if nargin < 4, method = 'TaylorSeries'; if ischar(lon) || isstring(lon), method = lon; lon = 0; end, end
    aeroreal_(h, lat, lon); a = 6378137; f = 1 / 298.257223563; gm = 3.986004418e14; w = 7.292115e-5; s = sind(lat); gn = zeros(size(h + lat));
    if strcmpi(method, 'TaylorSeries')
        b = a * (1 - f); m = w ^ 2 * a ^ 2 * b / gm;
        g0 = 9.7803253359 * (1 + 0.00193185265241 * s .^ 2) ./ sqrt(1 - f * (2 - f) * s .^ 2);
        g = g0 .* (1 - 2 / a * (1 + f + m - 2 * f * s .^ 2) .* h + 3 / a ^ 2 * h .^ 2);
    elseif strcmpi(method, 'Exact')
        [n, h] = deal(a ./ sqrt(1 - f * (2 - f) * s .^ 2), h + 0 * s); d = (n + h) .* cosd(lat); z = (n * (1 - f) ^ 2 + h) .* s;
        e = a * sqrt(f * (2 - f)); b = a * (1 - f); c = d .^ 2 + z .^ 2 - e ^ 2;
        u = sqrt(c / 2 .* (1 + sqrt(1 + 4 * e ^ 2 * z .^ 2 ./ c .^ 2))); v = sqrt(u .^ 2 + e ^ 2); t = atan2(z .* v, u .* d);
        k = sqrt((u .^ 2 + e ^ 2 * sin(t) .^ 2)) ./ v; q = @(u) ((1 + 3 * u .^ 2 / e ^ 2) .* atan(e ./ u) - 3 * u / e) / 2;
        q1 = 3 * (1 + u .^ 2 / e ^ 2) .* (1 - u / e .* atan(e ./ u)) - 1; q0 = q(b);
        gu = (-gm ./ v .^ 2 - w ^ 2 * a ^ 2 * e ./ v .^ 2 .* q1 / q0 .* (sin(t) .^ 2 / 2 - 1 / 6) + w ^ 2 * u .* cos(t) .^ 2) ./ k;
        gt = (w ^ 2 * a ^ 2 ./ v .* q(u) / q0 - w ^ 2 * v) .* sin(t) .* cos(t) ./ k;
        gx = (gu .* u ./ v .* cos(t) - gt .* sin(t)) ./ k; gz = (gu .* sin(t) + gt .* u ./ v .* cos(t)) ./ k;
        g = -(gx .* cosd(lat) + gz .* s); gn = -gx .* s + gz .* cosd(lat);
    else, error('aero:gravitywgs84:Method', 'The method must be ''TaylorSeries'' or ''Exact''.');
    end
end
function [gx, gy, gz] = gravityzonal(p, varargin)
    % Gravity with zonal harmonics at positions fixed to the planet, in m.
    aerosize_(p, 3, 'The position'); re = 6378136.3; gm = 3.986004415e14; j = [0.0010826269 -0.0000025323 -0.0000016204]; n = 2; k = 1;
    while k <= numel(varargin)
        v = varargin{k};
        if isnumeric(v) && isscalar(v), n = v;
        elseif strcmpi(v, 'Earth')
        elseif strcmpi(v, 'Custom') && numel(varargin) >= k + 3, [re, gm, j] = varargin{k + 1:k + 3}; n = numel(j) + 1; k = k + 3;
        elseif any(strcmpi(v, {'None', 'Warning', 'Error'}))
        else, error('aero:gravityzonal:Model', 'The planet must be ''Earth'', or ''Custom'' with radius, gravitational parameter and J values.');
        end
        k = k + 1;
    end
    if ~any(n == 2:numel(j) + 1), error('aero:gravityzonal:Degree', 'The degree must be a whole number from 2 to %d.', numel(j) + 1); end
    p = double(p); r = sqrt(sum(p .^ 2, 2)); s = p(:, 3) ./ r; a = ones(size(r)); b = 0 * r;
    % Legendre polynomials and their derivatives, step by step.
    p0 = a; p1 = s; d0 = b; d1 = a;
    for k = 2:n
        p2 = ((2 * k - 1) * s .* p1 - (k - 1) * p0) / k; d2 = d0 + (2 * k - 1) * p1; c = j(k - 1) * (re ./ r) .^ k;
        a = a - c .* ((k + 1) * p2 + s .* d2); b = b - c .* d2;
        [p0, p1, d0, d1] = deal(p1, p2, d1, d2);
    end
    f = -gm ./ r .^ 3; gx = f .* a .* p(:, 1); gy = f .* a .* p(:, 2); gz = f .* (a .* p(:, 3) - b .* r);
end

% ---- positions ----
function [f, r] = planet_(a)
    f = 1 / 298.257223563; r = 6378137;
    if numel(a) == 1 && (ischar(a{1}) || isstring(a{1}))
        if ~strcmpi(a{1}, 'WGS84'), error('aero:planet:Model', 'The model must be ''WGS84'', or a flattening and a radius.'); end
    elseif numel(a) == 2, [f, r] = a{:}; aeroreal_(f, r);
    elseif ~isempty(a), error('aero:planet:Model', 'Give the flattening and the radius of the planet.');
    end
end
function p = lla2ecef(lla, varargin)
    aerosize_(lla, 3, 'The position'); [f, r] = planet_(varargin); e = f * (2 - f);
    s = sind(lla(:, 1)); c = cosd(lla(:, 1)); h = lla(:, 3); n = r ./ sqrt(1 - e * s .^ 2);
    p = [(n + h) .* c .* cosd(lla(:, 2)), (n + h) .* c .* sind(lla(:, 2)), (n * (1 - e) + h) .* s];
end
function lla = ecef2lla(p, varargin)
    aerosize_(p, 3, 'The position'); [f, r] = planet_(varargin); [lat, h] = geodetic_(hypot(p(:, 1), p(:, 2)), p(:, 3), f, r);
    lla = [lat, atan2d(p(:, 2), p(:, 1)), h];
end
function [lat, h] = geodetic_(d, z, f, r)
    % From the reduced latitude, which a few steps make exact.
    e = f * (2 - f); b = atan2(z, (1 - f) * d);
    for k = 1:8
        l = atan2(z + e * (1 - f) / (1 - e) * r * sin(b) .^ 3, d - e * r * cos(b) .^ 3); b = atan2((1 - f) * sin(l), cos(l));
    end
    n = r ./ sqrt(1 - e * sin(l) .^ 2); h = d .* cos(l) + (z + e * n .* sin(l)) .* sin(l) - n; lat = l * 180 / pi;
end
function gd = geoc2geod(gc, r, varargin)
    aeroreal_(gc, r); [f, a] = planet_(varargin); gd = geodetic_(r .* cosd(gc), r .* sind(gc), f, a);
end
function [gc, r] = geod2geoc(gd, h, varargin)
    aeroreal_(gd, h); [f, a] = planet_(varargin); e = f * (2 - f); n = a ./ sqrt(1 - e * sind(gd) .^ 2);
    d = (n + h) .* cosd(gd); z = (n * (1 - e) + h) .* sind(gd); gc = atan2d(z, d); r = hypot(d, z);
end
function p = lla2flat(lla, llo, psi, href, varargin)
    aerosize_(lla, 3, 'The position'); [n, m] = flatradii_(llo, varargin); wrap = @(x) mod(x + 180, 360) - 180;
    dn = (lla(:, 1) - llo(1)) * pi / 180 / atan(1 / m); de = wrap(lla(:, 2) - llo(2)) * pi / 180 / atan(1 / (n * cosd(llo(1))));
    c = cosd(psi); s = sind(psi); p = [c * dn + s * de, c * de - s * dn, -lla(:, 3) - href];
end
function lla = flat2lla(p, llo, psi, href, varargin)
    aerosize_(p, 3, 'The position'); [n, m] = flatradii_(llo, varargin); c = cosd(psi); s = sind(psi);
    dn = c * p(:, 1) - s * p(:, 2); de = s * p(:, 1) + c * p(:, 2);
    lla = [llo(1) + dn * atan(1 / m) * 180 / pi, mod(llo(2) + de * atan(1 / (n * cosd(llo(1)))) * 180 / pi + 180, 360) - 180, -p(:, 3) - href];
end
function [n, m] = flatradii_(llo, a)
    if ~isnumeric(llo) || numel(llo) ~= 2, error('aero:flat:Reference', 'The reference must hold a latitude and a longitude.'); end
    [f, r] = planet_(a); e = f * (2 - f); q = 1 - e * sind(llo(1)) ^ 2; n = r / sqrt(q); m = n * (1 - e) / q;
end
function d = dcmecef2ned(lat, lon)
    aeroreal_(lat, lon); d = angle2dcm(lon(:) * pi / 180, -(lat(:) * pi / 180 + pi / 2), 0 * lat(:), 'ZYX');
end

% ---- attitude ----
function [i, j, k, l, e] = axes_(seq)
    if ~(ischar(seq) || isstring(seq)) || ~any(strcmpi(seq, {'ZYX', 'ZYZ', 'ZXY', 'ZXZ', 'YXZ', 'YXY', 'YZX', 'YZY', 'XYZ', 'XYX', 'XZY', 'XZX'})), error('aero:angle:Sequence', 'The rotation order must be one such as ''ZYX'' or ''ZXZ''.'); end
    n = upper(char(seq)) - 'W'; i = n(1); j = n(2); k = n(3); l = 6 - i - j; e = 1; if mod(j - i, 3) == 2, e = -1; end
end
function d = turn_(ax, a)
    a = reshape(a, 1, 1, []); d = zeros(3, 3, numel(a)); p = mod(ax, 3) + 1; q = mod(p, 3) + 1; c = cos(a); s = sin(a);
    d(ax, ax, :) = 1; d(p, p, :) = c; d(q, q, :) = c; d(p, q, :) = s; d(q, p, :) = -s;
end
function d = angle2dcm(r1, r2, r3, seq)
    if nargin < 4, seq = 'ZYX'; end
    aeroreal_(r1, r2, r3); [i, j, k] = axes_(seq); [r1, r2, r3] = aerorows_(double(r1(:)), double(r2(:)), double(r3(:)));
    d = pagemtimes(turn_(k, r3), pagemtimes(turn_(j, r2), turn_(i, r1)));
end
function dcmsize_(d)
    if ~isnumeric(d) || ~isreal(d) || size(d, 1) ~= 3 || size(d, 2) ~= 3 || ndims(d) > 3, error('aero:dcm:Size', 'A direction cosine matrix must be 3-by-3-by-M.'); end
end
function [r1, r2, r3] = dcm2angle(d, seq, lim)
    % Where two of the axes fall together only one angle is defined, and the third counts as zero.
    if nargin < 2, seq = 'ZYX'; end
    if nargin > 2 && ~any(strcmpi(lim, {'Default', 'ZeroR3'})), error('aero:dcm2angle:Limit', 'The third argument must be ''Default'' or ''ZeroR3''.'); end
    dcmsize_(d); [i, j, k, l, e] = axes_(seq); m = @(a, b) reshape(d(a, b, :), [], 1); one = @(x) max(min(x, 1), -1);
    if i ~= k
        r1 = atan2(-e * m(k, j), m(k, k)); r2 = asin(one(e * m(k, i))); r3 = atan2(-e * m(j, i), m(i, i)); c = abs(m(k, i)) > 1 - 1e-12;
        % Then M(j, k) and M(j, j) are sine and cosine of the first angle.
        s = e * m(j, k); q = m(j, j);
    else
        r1 = atan2(m(i, j), -e * m(i, l)); r2 = acos(one(m(i, i))); r3 = atan2(m(j, i), e * m(l, i)); c = abs(m(i, i)) > 1 - 1e-12;
        s = e * m(j, l); q = m(j, j);
    end
    a = atan2(s, q); r1(c) = a(c); r3(c) = 0;
end
function q = angle2quat(r1, r2, r3, seq)
    if nargin < 4, seq = 'ZYX'; end
    aeroreal_(r1, r2, r3); [i, j, k] = axes_(seq); [r1, r2, r3] = aerorows_(double(r1(:)), double(r2(:)), double(r3(:)));
    q = quatmultiply(quatmultiply(half_(i, r1), half_(j, r2)), half_(k, r3));
end
function q = half_(ax, a)
    q = zeros(numel(a), 4); q(:, 1) = cos(a / 2); q(:, ax + 1) = sin(a / 2);
end
function [r1, r2, r3] = quat2angle(q, seq)
    if nargin < 2, seq = 'ZYX'; end
    [r1, r2, r3] = dcm2angle(quat2dcm(q), seq);
end
function d = quat2dcm(q)
    q = quatnormalize(q); w = q(:, 1); x = q(:, 2); y = q(:, 3); z = q(:, 4);
    d = permute(reshape([1 - 2 * (y .^ 2 + z .^ 2), 2 * (x .* y - w .* z), 2 * (x .* z + w .* y), 2 * (x .* y + w .* z), 1 - 2 * (x .^ 2 + z .^ 2), 2 * (y .* z - w .* x), 2 * (x .* z - w .* y), 2 * (y .* z + w .* x), 1 - 2 * (x .^ 2 + y .^ 2)], [], 3, 3), [2 3 1]);
end
function q = dcm2quat(d)
    % From the largest component, so that nothing cancels.
    dcmsize_(d); n = size(d, 3); q = zeros(n, 4);
    for k = 1:n
        m = d(:, :, k); s = [trace(m); diag(m)]; [~, i] = max(s); v = [m(2, 3) - m(3, 2), m(3, 1) - m(1, 3), m(1, 2) - m(2, 1)];
        if i == 1, p = [1 + s(1), v];
        else, a = i - 1; p = [v(a), m(a, :) + m(:, a)']; p(i) = 1 + 2 * m(a, a) - s(1);
        end
        p = p / norm(p); if p(1) < 0, p = -p; end
        q(k, :) = p;
    end
end
function q = quatmultiply(p, r)
    if nargin < 2, r = p; end
    aerosize_(p, 4, 'The quaternion'); aerosize_(r, 4, 'The quaternion'); [p, r] = aerorows_(p, r);
    q = [p(:, 1) .* r(:, 1) - sum(p(:, 2:4) .* r(:, 2:4), 2), p(:, 1) .* r(:, 2:4) + r(:, 1) .* p(:, 2:4) + cross(p(:, 2:4), r(:, 2:4), 2)];
end
function q = quatconj(q), aerosize_(q, 4, 'The quaternion'); q(:, 2:4) = -q(:, 2:4); end
function n = quatnorm(q), aerosize_(q, 4, 'The quaternion'); n = sum(q .^ 2, 2); end
function n = quatmod(q), n = sqrt(quatnorm(q)); end
function q = quatinv(q), q = quatconj(q) ./ quatnorm(q); end
function q = quatnormalize(q), q = q ./ quatmod(q); end
function v = quatrotate(q, r)
    aerosize_(r, 3, 'The vector'); d = quat2dcm(q); [~, r] = aerorows_(q, r); if size(d, 3) < size(r, 1), d = repmat(d, 1, 1, size(r, 1)); end
    v = reshape(pagemtimes(d, reshape(r.', 3, 1, [])), 3, []).';
end
function q = quatdivide(p, r), q = quatmultiply(quatinv(r), p); end
function q = quatexp(p)
    aerosize_(p, 4, 'The quaternion'); t = sqrt(sum(p(:, 2:4) .^ 2, 2)); q = exp(p(:, 1)) .* [cos(t), p(:, 2:4) .* sin(t) ./ max(t, realmin)];
end
function q = quatlog(p)
    p = quatnormalize(p); s = sqrt(sum(p(:, 2:4) .^ 2, 2)); q = [0 * s, p(:, 2:4) .* atan2(s, p(:, 1)) ./ max(s, realmin)];
end
function q = quatpower(p, t), aeroreal_(t); q = quatexp(t(:) .* quatlog(p)); end
function q = quatinterp(p, r, f, method)
    if nargin < 4, method = 'slerp'; end
    aeroreal_(f); aerosize_(p, 4, 'The quaternion'); aerosize_(r, 4, 'The quaternion'); [p, r, f] = aerorows_(quatnormalize(p), quatnormalize(r), f(:));
    if any(f < 0 | f > 1), error('aero:quatinterp:Fraction', 'The fraction must be from 0 to 1.'); end
    s = sum(p .* r, 2) < 0; r(s, :) = -r(s, :);
    switch lower(char(method))
        case 'slerp', q = quatmultiply(p, quatpower(quatmultiply(quatconj(p), r), f));
        case 'lerp', q = p + f .* (r - p);
        case 'nlerp', q = quatnormalize(p + f .* (r - p));
        otherwise, error('aero:quatinterp:Method', 'The method must be ''slerp'', ''lerp'' or ''nlerp''.');
    end
end

% ---- flight parameters ----
function d = dcmbody2wind(alpha, beta)
    aeroreal_(alpha, beta); [a, b] = aerorows_(alpha(:), beta(:)); d = pagemtimes(turn_(3, b), turn_(2, -a));
end
function [a, b] = dcm2alphabeta(d)
    dcmsize_(d); a = reshape(atan2(d(3, 1, :) * -1, d(3, 3, :)), [], 1); b = reshape(asin(max(min(d(1, 2, :), 1), -1)), [], 1);
end
function [a, b] = alphabeta(v)
    aerosize_(v, 3, 'The velocity'); a = atan2(v(:, 3), v(:, 1)); b = asin(v(:, 2) ./ max(airspeed(v), realmin));
end
function s = airspeed(v), aerosize_(v, 3, 'The velocity'); s = sqrt(sum(v .^ 2, 2)); end
function m = machnumber(v, a), aeroreal_(a); m = airspeed(v) ./ a(:); end
function q = dpressure(v, rho), aeroreal_(rho); q = rho(:) .* airspeed(v) .^ 2 / 2; end
function r = rrtheta(t, m, g), gamma_(g, t, m); r = t .* (1 + (g - 1) / 2 .* m .^ 2) / 288.15; end
function r = rrdelta(p, m, g), gamma_(g, p, m); r = p .* (1 + (g - 1) / 2 .* m .^ 2) .^ (g ./ (g - 1)) / 101325; end
function r = rrsigma(d, m, g), gamma_(g, d, m); r = d .* (1 + (g - 1) / 2 .* m .^ 2) .^ (1 ./ (g - 1)) / 1.225; end
function gamma_(g, varargin)
    aeroreal_(g, varargin{:}); if any(g(:) <= 1), error('aero:gas:Gamma', 'The specific heat ratio must be greater than 1.'); end
end
function o = correctairspeed(v, a, p0, from, to, varargin)
    % Airspeeds in m/s, true, calibrated or equivalent; the equations are solved without tables.
    aeroreal_(v, a, p0); names = {'TAS', 'CAS', 'EAS'};
    if ~any(strcmpi(from, names)) || ~any(strcmpi(to, names)), error('aero:correctairspeed:Type', 'The airspeeds must be ''TAS'', ''CAS'' or ''EAS''.'); end
    v = double(v); a0 = 340.294; ps = 101325; s = sqrt(p0 / ps);
    switch upper(char(from))
        case 'TAS', m = v ./ a;
        case 'EAS', m = v ./ (a0 * s);
        case 'CAS', m = impactmach_(impact_(v / a0) * ps ./ p0);
    end
    switch upper(char(to))
        case 'TAS', o = m .* a;
        case 'EAS', o = m * a0 .* s;
        case 'CAS', o = a0 * impactmach_(impact_(m) .* p0 / ps);
    end
end
function q = impact_(m)
    % Impact pressure over static pressure, behind a normal shock above Mach 1.
    q = (1 + 0.2 * m .^ 2) .^ 3.5 - 1; i = m > 1; q(i) = 166.9215801 * m(i) .^ 7 ./ (7 * m(i) .^ 2 - 1) .^ 2.5 - 1;
end
function m = impactmach_(q)
    m = sqrt(5 * ((q + 1) .^ (2 / 7) - 1)); i = m > 1; if any(i(:)), m(i) = inverse_(@impact_, q(i), 1, 1e3); end
end
function x = inverse_(f, y, lo, hi)
    % Where a monotonic function has these values, by halving.
    a = lo * ones(size(y)); b = hi * ones(size(y)); up = f(hi) > f(lo); bad = ~(y >= min(f(lo), f(hi)) - 1e-14 & y <= max(f(lo), f(hi)) + 1e-14);
    for k = 1:200
        c = (a + b) / 2; if lo >= 1, c = sqrt(a .* b); end
        i = (f(c) < y) == up; a(i) = c(i); b(~i) = c(~i);
    end
    x = (a + b) / 2; x(bad) = NaN;
end

% ---- gas dynamics ----
function [y, x, g, t] = gas_(g, x, t)
    aeroreal_(x); gamma_(g); if ~(ischar(t) || isstring(t)), error('aero:gas:Type', 'The type of the input must be a text.'); end
    x = double(x); t = lower(char(t)); y = [];
    if ~isscalar(g) && ~isscalar(x) && ~isequal(size(g), size(x)), error('aero:gas:Size', 'The inputs must have the same size, or be scalars.'); end
    if ~isscalar(g), error('aero:gas:Gamma', 'The specific heat ratio must be a scalar.'); end
    if any(x(:) < 0), error('aero:gas:Range', 'The input must not be negative.'); end
end
function gasrange_(m)
    if any(isnan(m(:))), error('aero:gas:Range', 'The input is outside of the possible range.'); end
end
function [m, t, p, rho, area] = flowisentropic(g, x, type)
    if nargin < 3, type = 'mach'; end
    [~, x, g, type] = gas_(g, x, type); k = (g - 1) / 2; f = @(m) ((1 + k * m .^ 2) / (1 + k)) .^ ((g + 1) / (4 * k)) ./ m;
    ratio = @(e) sqrt((x .^ -e - 1) / k);
    switch type
        case 'mach', m = x;
        case 'temp', m = ratio(1);
        case 'pres', m = ratio((g - 1) / g);
        case 'dens', m = ratio(g - 1);
        case 'sub', m = inverse_(f, x, 1e-300, 1); m(isinf(x)) = 0;
        case 'sup', m = inverse_(f, x, 1, 1e6);
        otherwise, error('aero:gas:Type', 'Unknown type ''%s''.', type);
    end
    if ~isreal(m), m = NaN; end
    gasrange_(m); t = 1 ./ (1 + k * m .^ 2); p = t .^ (g / (g - 1)); rho = t .^ (1 / (g - 1)); area = f(m);
end
function [m, t, p, rho, down, p0, p1] = flownormalshock(g, x, type)
    if nargin < 3, type = 'mach'; end
    [~, x, g, type] = gas_(g, x, type);
    P = @(m) 1 + 2 * g / (g + 1) * (m .^ 2 - 1); R = @(m) (g + 1) * m .^ 2 ./ ((g - 1) * m .^ 2 + 2);
    D = @(m) sqrt(((g - 1) * m .^ 2 + 2) ./ (2 * g * m .^ 2 - (g - 1))); P0 = @(m) R(m) .^ (g / (g - 1)) .* P(m) .^ (-1 / (g - 1));
    P1 = @(m) ((g + 1) / 2 * m .^ 2) .^ (-g / (g - 1)) .* P(m) .^ (1 / (g - 1)); lim = 1e6;
    switch type
        case 'mach', m = x; m(m < 1) = NaN;
        case 'temp', m = inverse_(@(m) P(m) ./ R(m), x, 1, lim);
        case 'pres', m = inverse_(P, x, 1, lim);
        case 'dens', m = inverse_(R, x, 1, lim);
        case 'down', m = inverse_(D, x, 1, lim);
        case 'totalp', m = inverse_(P0, x, 1, lim);
        case 'pito', m = inverse_(P1, x, 1, lim);
        otherwise, error('aero:gas:Type', 'Unknown type ''%s''.', type);
    end
    gasrange_(m); p = P(m); rho = R(m); t = p ./ rho; down = D(m); p0 = P0(m); p1 = P1(m);
end
function [m, nu, mu] = flowprandtlmeyer(g, x, type)
    if nargin < 3, type = 'mach'; end
    [~, x, g, type] = gas_(g, x, type); c = sqrt((g + 1) / (g - 1)); f = @(m) c * atand(sqrt(m .^ 2 - 1) / c) - atand(sqrt(m .^ 2 - 1));
    switch type
        case 'mach', m = x; m(m < 1) = NaN;
        case 'nu', m = inverse_(f, x, 1, 1e6);
        case 'mu', m = 1 ./ sind(x); m(x > 90) = NaN;
        otherwise, error('aero:gas:Type', 'Unknown type ''%s''.', type);
    end
    gasrange_(m); nu = f(m); mu = asind(1 ./ m);
end
function [m, t, p, rho, v, t0, p0] = flowrayleigh(g, x, type)
    if nargin < 3, type = 'mach'; end
    [~, x, g, type] = gas_(g, x, type); k = (g - 1) / 2; lim = 1e6; low = 1e-12; top = 1 / sqrt(g);
    P = @(m) (1 + g) ./ (1 + g * m .^ 2); T = @(m) (m .* P(m)) .^ 2; V = @(m) m .^ 2 .* P(m);
    T0 = @(m) T(m) .* (1 + k * m .^ 2) / (1 + k); P0 = @(m) P(m) .* ((1 + k * m .^ 2) / (1 + k)) .^ (g / (g - 1));
    switch type
        case 'mach', m = x;
        case 'templo', m = inverse_(T, x, low, top);
        case 'temphi', m = inverse_(T, x, top, lim);
        case 'pres', m = sqrt(((1 + g) ./ x - 1) / g);
        case 'dens', m = inverse_(V, 1 ./ x, low, lim);
        case 'velo', m = inverse_(V, x, low, lim);
        case 'totaltsub', m = inverse_(T0, x, low, 1);
        case 'totaltsup', m = inverse_(T0, x, 1, lim);
        case 'totalpsub', m = inverse_(P0, x, low, 1);
        case 'totalpsup', m = inverse_(P0, x, 1, lim);
        otherwise, error('aero:gas:Type', 'Unknown type ''%s''.', type);
    end
    if ~isreal(m), m = NaN; end
    gasrange_(m); t = T(m); p = P(m); v = V(m); rho = 1 ./ v; t0 = T0(m); p0 = P0(m);
end
function [m, t, p, rho, v, p0, l] = flowfanno(g, x, type)
    if nargin < 3, type = 'mach'; end
    [~, x, g, type] = gas_(g, x, type); k = (g - 1) / 2; lim = 1e6; low = 1e-12;
    T = @(m) (1 + k) ./ (1 + k * m .^ 2); P = @(m) sqrt(T(m)) ./ m; V = @(m) m .* sqrt(T(m)); P0 = @(m) T(m) .^ (-(g + 1) / (4 * k)) ./ m;
    L = @(m) (1 - m .^ 2) ./ (g * m .^ 2) + (g + 1) / (2 * g) * log(m .^ 2 .* T(m));
    switch type
        case 'mach', m = x;
        case 'temp', m = sqrt(((1 + k) ./ x - 1) / k);
        case 'pres', m = inverse_(P, x, low, lim);
        case 'dens', m = inverse_(V, 1 ./ x, low, lim);
        case 'velo', m = inverse_(V, x, low, lim);
        case 'totalpsub', m = inverse_(P0, x, low, 1);
        case 'totalpsup', m = inverse_(P0, x, 1, lim);
        case 'fannosub', m = inverse_(L, x, low, 1);
        case 'fannosup', m = inverse_(L, x, 1, lim);
        otherwise, error('aero:gas:Type', 'Unknown type ''%s''.', type);
    end
    if ~isreal(m), m = NaN; end
    gasrange_(m); t = T(m); p = P(m); v = V(m); rho = 1 ./ v; p0 = P0(m); l = L(m);
end

% ---- orbits ----
function [r, v] = keplerian2ijk(a, ecc, incl, raan, argp, nu, varargin)
    % Metres and degrees; for circular and equatorial orbits angles may be given by name.
    aeroreal_(a, ecc, incl); gm = 3.986004418e14; if isempty(raan), raan = 0; end, if isempty(argp), argp = 0; end
    for k = 1:2:numel(varargin)
        if k == numel(varargin), error('aero:orbit:Option', 'Options come as names and values.'); end
        switch lower(char(varargin{k}))
            case 'truelon', nu = varargin{k + 1}; raan = 0; argp = 0;
            case 'arglat', nu = varargin{k + 1}; argp = 0;
            case 'lonper', argp = varargin{k + 1}; raan = 0;
            otherwise, error('aero:orbit:Option', 'Unknown option ''%s''.', char(varargin{k}));
        end
    end
    aeroreal_(raan, argp, nu); if any(ecc < 0) || any(a .* (1 - ecc .^ 2) <= 0), error('aero:orbit:Shape', 'The eccentricity and the semi-major axis do not describe an orbit.'); end
    p = a * (1 - ecc ^ 2); q = angle2dcm(raan * pi / 180, incl * pi / 180, argp * pi / 180, 'ZXZ')';
    r = q * (p / (1 + ecc * cosd(nu)) * [cosd(nu); sind(nu); 0]); v = q * (sqrt(gm / p) * [-sind(nu); ecc + cosd(nu); 0]);
end
function [a, ecc, incl, raan, argp, nu, truelon, arglat, lonper] = ijk2keplerian(r, v)
    if ~isnumeric(r) || ~isnumeric(v) || numel(r) ~= 3 || numel(v) ~= 3, error('aero:orbit:Size', 'Position and velocity must have three elements.'); end
    gm = 3.986004418e14; r = double(r(:)); v = double(v(:)); h = cross(r, v); n = [-h(2); h(1); 0]; e = cross(v, h) / gm - r / norm(r); ecc = norm(e);
    a = 1 / (2 / norm(r) - v' * v / gm); incl = acosd(max(min(h(3) / norm(h), 1), -1));
    % Angle from x to y, counted about the axis z.
    ang = @(x, y, z) mod(atan2d(z' * cross(x, y) / norm(z), x' * y), 360); k = [0; 0; 1]; i = [1; 0; 0];
    flat = norm(n) <= 1e-9 * norm(h); round = ecc < 1e-9; [raan, argp, nu, truelon, arglat, lonper] = deal(NaN);
    if ~flat, raan = ang(i, n, k); arglat = ang(n, r, h); end
    if ~round, nu = ang(e, r, h); if flat, lonper = ang(i, e, h); else, argp = ang(n, e, h); lonper = mod(raan + argp, 360); end, end
    if flat, truelon = ang(i, r, h); else, truelon = mod(raan + arglat, 360); end
end

% ---- dates and units ----
function d = daynum_(varargin)
    % Dates as day numbers: datetime, text, rows of a date vector, or year, month, day and time.
    if nargin == 1 && isnumeric(varargin{1}) && ~any(size(varargin{1}, 2) == [3 6]), error('aero:date:Size', 'A date vector must have 3 or 6 columns.'); end
    if nargin > 1 && ~ischar(varargin{1}) && ~isstring(varargin{1}) && ~any(nargin == [3 6]), error('aero:date:Size', 'Give year, month and day, and perhaps hour, minute and second.'); end
    d = datenum(varargin{:});
end
function j = juliandate(varargin), j = daynum_(varargin{:}) + 1721058.5; end
function j = mjuliandate(varargin), j = daynum_(varargin{:}) - 678942; end
function y = decyear(varargin)
    d = daynum_(varargin{:}); v = datevec(d(:)); a = datenum(v(:, 1), 1, 1); y = reshape(v(:, 1) + (d(:) - a) ./ (datenum(v(:, 1) + 1, 1, 1) - a), size(d));
end
function y = leapyear(y), aeroreal_(y); y = mod(y, 4) == 0 & (mod(y, 100) ~= 0 | mod(y, 400) == 0); end
function y = unitconv_(x, from, to, names, k)
    if ~isnumeric(x), error('aero:unit:Type', 'The value must be numeric.'); end
    if ~(ischar(from) || isstring(from)) || ~(ischar(to) || isstring(to)), error('aero:unit:Name', 'The units must be texts.'); end
    a = strcmp(from, names); b = strcmp(to, names);
    if ~any(a) || ~any(b), error('aero:unit:Name', 'The units must be among: %s.', strjoin(names, ', ')); end
    y = double(x) * (k(a) / k(b));
end
function y = convvel(x, a, b), y = unitconv_(x, a, b, {'ft/s', 'm/s', 'km/s', 'in/s', 'km/h', 'mph', 'kts', 'ft/min'}, [0.3048 1 1000 0.0254 1/3.6 0.44704 1852/3600 0.00508]); end
function y = convlength(x, a, b), y = unitconv_(x, a, b, {'ft', 'm', 'km', 'in', 'mi', 'naut mi'}, [0.3048 1 1000 0.0254 1609.344 1852]); end
function y = convforce(x, a, b), y = unitconv_(x, a, b, {'lbf', 'N'}, [4.4482216152605 1]); end
function y = convmass(x, a, b), y = unitconv_(x, a, b, {'lbm', 'kg', 'slug'}, [0.45359237 1 4.4482216152605/0.3048]); end
function y = convang(x, a, b), y = unitconv_(x, a, b, {'deg', 'rad', 'rev'}, [pi/180 1 2*pi]); end
function y = convangvel(x, a, b), y = unitconv_(x, a, b, {'deg/s', 'rad/s', 'rpm'}, [pi/180 1 pi/30]); end
function y = convangacc(x, a, b), y = unitconv_(x, a, b, {'deg/s^2', 'rad/s^2', 'rpm/s'}, [pi/180 1 pi/30]); end
function y = convacc(x, a, b), y = unitconv_(x, a, b, {'ft/s^2', 'm/s^2', 'km/s^2', 'in/s^2', 'km/h-s', 'mph-s', 'G''s'}, [0.3048 1 1000 0.0254 1/3.6 0.44704 9.80665]); end
function y = convpres(x, a, b), y = unitconv_(x, a, b, {'psi', 'Pa', 'psf', 'atm'}, [4.4482216152605/0.0254^2 1 4.4482216152605/0.3048^2 101325]); end
function y = convdensity(x, a, b), y = unitconv_(x, a, b, {'lbm/ft^3', 'kg/m^3', 'slug/ft^3', 'lbm/in^3'}, [0.45359237/0.3048^3 1 4.4482216152605/0.3048^4 0.45359237/0.0254^3]); end
function y = convtemp(x, a, b)
    n = {'K', 'F', 'C', 'R'}; k = [1 5/9 1 5/9]; o = [0 459.67 273.15 0]; y = unitconv_(x, a, a, n, k); unitconv_(x, b, b, n, k);
    i = strcmp(a, n); j = strcmp(b, n); y = (y + o(i)) * k(i) / k(j) - o(j);
end

% ---- for blocks ----
function r = angles_(d, seq), [a, b, c] = dcm2angle(d, seq); r = [a; b; c]; end
function r = alphabeta_(d), [a, b] = dcm2alphabeta(d); r = [a; b]; end
function [a, b, v] = incidence_(u), [a, b] = alphabeta(u(:).'); v = airspeed(u(:).'); end
function [m, h] = splitlla_(l), m = l(1:2).'; h = l(3); end
function g = zonal_(x, n), [a, b, c] = gravityzonal(x(:).', n); g = [a; b; c]; end
function [a, b, c] = ratios_(m, g, t, p, r)
    % A simulation tries its blocks with zeros first.
    if g == 0, g = NaN; end
    a = rrtheta(t, m, g); b = rrdelta(p, m, g); c = rrsigma(r, m, g);
end
