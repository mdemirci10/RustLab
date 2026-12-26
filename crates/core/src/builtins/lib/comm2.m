% Digital communications, second part: codes, interleavers, OFDM, pulse shapes and error rates.

% --- convolutional codes ---
function t = poly2trellis(K, G, F)
    % Shift registers of lengths K; octal generators in G (inputs x outputs), octal feedback in F
    if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    K = double(K(:)).'; k = numel(K); n = size(G, 2); if any(K < 1 | K ~= round(K)) || size(G, 1) ~= k, error('comm:poly2trellis:size', 'The generators must have a row for each constraint length.'); end, if sum(K - 1) > 16, error('comm:poly2trellis:size', 'The code has too many states.'); end
    g = oct2dec(G); if any(any(g >= 2 .^ K.')), error('comm:poly2trellis:generator', 'A generator is longer than the constraint length.'); end, f = []; if nargin > 2, f = oct2dec(F(:)).'; if numel(f) ~= k || any(f >= 2 .^ K) || any(f < 2 .^ (K - 1)), error('comm:poly2trellis:feedback', 'Each feedback polynomial must have the constraint length of its input.'); end, end
    v = K - 1; S = 2 ^ sum(v); U = 2 ^ k; [u, s] = meshgrid(0:U - 1, 0:S - 1); next = zeros(S, U); out = next; o = zeros(S, U, n); low = sum(v);
    for i = 1:k
        low = low - v(i); r = mod(floor(s / 2 ^ low), 2 ^ v(i)); b = mod(floor(u / 2 ^ (k - i)), 2); if ~isempty(f), b = xor_(b, parity_(bitand(r, mod(f(i), 2 ^ v(i))))); end, w = b * 2 ^ v(i) + r; for j = 1:n, o(:, :, j) = xor_(o(:, :, j), parity_(bitand(w, g(i, j)))); end, next = next + floor(w / 2) * 2 ^ low;
    end
    for j = 1:n, out = 2 * out + o(:, :, j); end, t = struct('numInputSymbols', U, 'numOutputSymbols', 2 ^ n, 'numStates', S, 'nextStates', next, 'outputs', trellisoct_(out));
end
function y = xor_(a, b), y = double(a ~= b); end
function p = parity_(x), p = zeros(size(x)); while any(x(:)), p = xor_(p, mod(x, 2)); x = floor(x / 2); end, end
function d = oct2dec(o), d = zeros(size(o)); for k = 1:numel(o), s = sprintf('%d', o(k)); if any(s > '7' | s < '0'), error('comm:oct2dec:input', 'The numbers must hold only the digits 0 to 7.'); end, d(k) = polyval(s - '0', 8); end, end
function o = trellisoct_(d), o = zeros(size(d)); p = 1; while any(d(:)), o = o + mod(d, 8) * p; d = floor(d / 8); p = 10 * p; end, end
function [ok, why] = istrellis(t)
    ok = false; why = 'The trellis must be a structure with numInputSymbols, numOutputSymbols, numStates, nextStates and outputs.'; if ~isstruct(t) || ~all(isfield(t, {'numInputSymbols', 'numOutputSymbols', 'numStates', 'nextStates', 'outputs'})), return, end
    s = [t.numStates, t.numInputSymbols]; if ~isequal(size(t.nextStates), s) || ~isequal(size(t.outputs), s), why = 'nextStates and outputs must have numStates rows and numInputSymbols columns.'; elseif any(mod(log2([t.numInputSymbols, t.numOutputSymbols]), 1)), why = 'The numbers of symbols must be powers of 2.'; elseif any(t.nextStates(:) < 0 | t.nextStates(:) >= t.numStates | mod(t.nextStates(:), 1)), why = 'nextStates must hold numbers of states.'; elseif any(oct2dec(t.outputs(:)) >= t.numOutputSymbols), why = 'An output is not a symbol of the code.'; else, ok = true; why = ''; end
end
function [k, n, out] = trellisbits_(t), [ok, why] = istrellis(t); if ~ok, error('comm:trellis', '%s', why); end, k = log2(t.numInputSymbols); n = log2(t.numOutputSymbols); out = oct2dec(t.outputs); end
function [y, s] = convenc(x, t, varargin)
    [k, n, out] = trellisbits_(t); commbits_(x); if mod(numel(x), k), error('comm:convenc:length', 'The length of the message must be a multiple of %d.', k); end, p = []; s = 0; for a = varargin, if ~isscalar(a{1}), p = a{1}; else, s = a{1}; end, end
    u = reshape(double(x), k, []); [y, s] = convenc_(t.nextStates, out, 2 .^ (k - 1:-1:0) * u, s); y = reshape(symbits_(y, n), [], 1); if ~isempty(p), p = puncture_(p, numel(y)); y = y(p); end, if isrow(x), y = y.'; end
end
function b = symbits_(s, n), b = mod(floor(s(:).' ./ 2 .^ (n - 1:-1:0).'), 2); end
function p = puncture_(p, n), if any(p(:) ~= 0 & p(:) ~= 1) || mod(n, numel(p)), error('comm:puncture', 'The puncture pattern must hold zeros and ones, and its length must divide the length of the code.'); end, p = repmat(p(:) == 1, n / numel(p), 1); end
function commbits_(x), if ~(isnumeric(x) || islogical(x)) || any(x(:) ~= 0 & x(:) ~= 1), error('comm:bits', 'The message must hold only zeros and ones.'); end, end
function x = vitdec(y, t, depth, mode, kind, varargin)
    if nargin < 5, error('MATLAB:minrhs', 'Not enough input arguments.'); end, [k, n, out] = trellisbits_(t); m = find(strcmp(mode, {'trunc', 'term', 'cont'})); if isempty(m), error('comm:vitdec:mode', 'The operation mode must be ''trunc'', ''term'' or ''cont''.'); end, if ~isscalar(depth) || depth < 1 || depth ~= round(depth), error('comm:vitdec:depth', 'The traceback depth must be a positive whole number.'); end
    d = double(y(:)); switch kind, case 'hard', commbits_(y); d = 1 - 2 * d; case 'unquant', case 'soft', if isempty(varargin), error('comm:vitdec:soft', 'Give the number of soft decision bits.'); end, q = 2 ^ varargin{1} - 1; varargin(1) = []; if any(d < 0 | d > q | d ~= round(d)), error('comm:vitdec:soft', 'Soft decisions must be whole numbers from 0 to %d.', q); end, d = 1 - 2 * d / q; otherwise, error('comm:vitdec:type', 'The decision type must be ''hard'', ''soft'' or ''unquant''.'); end
    if ~isempty(varargin) && ~isempty(varargin{1}), p = varargin{1}; m1 = sum(p(:) == 1); if ~m1 || mod(numel(d), m1), error('comm:puncture', 'The length of the code does not fit the puncture pattern.'); end, p = puncture_(p, numel(d) / m1 * numel(p)); e = zeros(numel(p), 1); e(p) = d; d = e; end, if numel(varargin) > 1 && ~isempty(varargin{2}), e = varargin{2}; d(e(:) == 1) = 0; end
    if mod(numel(d), n), error('comm:vitdec:length', 'The length of the code must be a multiple of %d.', n); end, x = reshape(symbits_(viterbi_(t.nextStates, out, n, d, depth, m - 1), k), [], 1); if isrow(y), x = x.'; end
end
function s = distspec(t, n)
    % Free distance and the first terms of the weight spectrum
    if nargin < 2, n = 1; end, [k, ~, out] = trellisbits_(t); S = t.numStates; U = t.numInputSymbols; w = zeros(S, U); for i = 1:S, w(i, :) = sum(symbits_(out(i, :), 16), 1); end, iw = sum(symbits_(0:U - 1, 16), 1); m = Inf(S, 1); A = {}; cap = 0; dist = Inf;
    for u = 2:U, q = t.nextStates(1, u) + 1; if q > 1, m(q) = min(m(q), w(1, u)); else, dist = min(dist, w(1, u)); end, end, for r = 1:S * 2, for i = 2:S, for u = 1:U, q = t.nextStates(i, u) + 1; if q == 1, dist = min(dist, m(i) + w(i, u)); else, m(q) = min(m(q), m(i) + w(i, u)); end, end, end, end
    top = dist + n - 1; N = zeros(S, top + 1); B = N; done = zeros(2, top + 1); for u = 2:U, q = t.nextStates(1, u) + 1; if w(1, u) <= top, if q == 1, done(:, w(1, u) + 1) = done(:, w(1, u) + 1) + [1; iw(u)]; else, N(q, w(1, u) + 1) = N(q, w(1, u) + 1) + 1; B(q, w(1, u) + 1) = B(q, w(1, u) + 1) + iw(u); end, end, end, r = 0;
    while any(N(:)), r = r + 1; if r > S * (top + 2), error('comm:distspec:catastrophic', 'The code is catastrophic.'); end, N1 = 0 * N; B1 = N1; for i = 2:S, if ~any(N(i, :)), continue, end, for u = 1:U, q = t.nextStates(i, u) + 1; d = w(i, u); c = [zeros(1, d), N(i, 1:max(0, top + 1 - d))]; b = [zeros(1, d), B(i, 1:max(0, top + 1 - d))] + iw(u) * c; c = c(1:top + 1); b = b(1:top + 1); if q == 1, done = done + [c; b]; else, N1(q, :) = N1(q, :) + c; B1(q, :) = B1(q, :) + b; end, end, end, N = N1; B = B1; end
    s = struct('dfree', dist, 'weight', done(2, dist + 1:end), 'event', done(1, dist + 1:end));
end

% --- finite fields and block codes ---
function p = gfprim_(m), if ~isscalar(m) || ~any(m == 1:16), error('comm:gf:order', 'The order of the field must be a whole number from 1 to 16.'); end, p = [3 7 11 19 37 67 137 285 529 1033 2053 4179 8219 17475 32771 69643](m); end
function p = primpoly(m, varargin), p = gfprim_(m); if ~any(strcmp(varargin, 'nodisplay')), b = dec2bin(p) - '0'; t = {}; for k = find(b), e = numel(b) - k; if e > 1, t{end+1} = sprintf('D^%d', e); elseif e, t{end+1} = 'D^1'; else, t{end+1} = '1'; end, end, fprintf('\nPrimitive polynomial(s) = \n\n%s\n\n', strjoin(t, '+')); end, end
function [e, l] = gftab_(m, prim)
    % Powers of the primitive element, and logarithms (of x at x + 1)
    persistent T; key = sprintf('p%d', prim); if isfield(T, key), t = T.(key); else, q = 2 ^ m; if prim < q || prim >= 2 * q, error('comm:gf:poly', 'The primitive polynomial does not fit the field.'); end, x = 1; e = zeros(1, q - 1); l = zeros(1, q); for k = 1:q - 1, if x == 1 && k > 1, error('comm:gf:poly', 'The polynomial is not primitive.'); end, e(k) = x; l(x + 1) = k - 1; x = 2 * x; if x >= q, x = bitxor(x, prim); end, end, t = struct('e', e, 'l', l); T.(key) = t; end, e = t.e; l = t.l;
end
function r = gfmul_(a, b, m, prim), [e, l] = gftab_(m, prim); s = l(a + 1); u = l(b + 1); if isequal(size(a), size(b)), s = reshape(s, size(a)); u = reshape(u, size(b)); else, s = reshape(s, size(a)); u = reshape(u, size(b)); end, r = reshape(e(mod(s + u, 2 ^ m - 1) + 1), size(s + u)) .* (a ~= 0 & b ~= 0); end
function r = gfinv_(a, m, prim), if any(a(:) == 0), error('comm:gf:zero', 'Division by zero.'); end, [e, l] = gftab_(m, prim); r = reshape(e(mod(-l(a + 1), 2 ^ m - 1) + 1), size(a)); end
function [g, t] = rsgenpoly(n, k, prim, b)
    m = blockfield_(n, k); if nargin < 3 || isempty(prim), prim = gfprim_(m); end, if nargin < 4 || isempty(b), b = 1; end, if mod(n - k, 2), error('comm:rsgenpoly:parity', 'N - K must be even.'); end, e = gftab_(m, prim); p = 1; for j = b:b + n - k - 1, r = e(mod(j, 2 ^ m - 1) + 1); p = bitxor([p, 0], [0, gfmul_(p, r, m, prim)]); end, g = gf(p, m, prim); t = (n - k) / 2;
end
function m = blockfield_(n, k), if ~isscalar(n) || ~isscalar(k) || any([n k] ~= round([n k])) || k < 1 || k >= n, error('comm:code:size', 'N and K must be whole numbers with 0 < K < N.'); end, m = log2(n + 1); if m ~= round(m) || m < 2 || m > 16, error('comm:code:length', 'N must be 2^m - 1 with m from 2 to 16.'); end, end
function c = gfparity_(x, g, m, prim)
    % Remainders of the rows of x, shifted, divided by g
    r = numel(g) - 1; c = zeros(size(x, 1), r); for k = 1:size(x, 2), f = bitxor(x(:, k), c(:, 1)); c = bitxor([c(:, 2:end), zeros(size(x, 1), 1)], gfmul_(f, g(2:end), m, prim)); end
end
function y = rsenc(x, n, k, varargin)
    [b, g, at] = rsargs_(x, n, k, varargin); m = x.m; if size(x.x, 2) ~= k, error('comm:rsenc:size', 'The message must have K = %d columns.', k); end, d = double(x.x); c = gfparity_(d, g, m, x.prim_poly); if at, d = [d, c]; else, d = [c, d]; end, y = gf(d, m, x.prim_poly);
end
function [b, g, at] = rsargs_(x, n, k, a)
    if ~isa(x, 'gf'), error('comm:rs:type', 'The message must be a Galois array; use gf(x, m).'); end, if any([n k] ~= round([n k])) || k < 1 || k >= n || n > 2 ^ x.m - 1, error('comm:rs:size', 'N and K must be whole numbers with 0 < K < N <= 2^m - 1.'); end, if mod(n - k, 2), error('comm:rs:parity', 'N - K must be even.'); end
    b = 1; g = []; at = true; for v = a, if ischar(v{1}) || isstring(v{1}), if ~any(strcmpi(v{1}, {'end', 'beginning'})), error('comm:rs:position', 'The position must be ''end'' or ''beginning''.'); end, at = strcmpi(v{1}, 'end'); elseif ~isempty(v{1}), g = v{1}; if isa(g, 'gf'), g = double(g.x); end, end, end
    N = 2 ^ x.m - 1; p = x.prim_poly; if isempty(g), g = rsgenpoly(N, N - n + k, p, 1); g = double(g.x); elseif numel(g) ~= n - k + 1 || g(1) ~= 1, error('comm:rs:genpoly', 'The generator polynomial must be monic of degree N - K.'); else, for b = 0:N - 1, h = rsgenpoly(N, N - n + k, p, b); if isequal(double(h.x), g(:).'), return, end, end, error('comm:rs:genpoly', 'The roots of the generator polynomial must be consecutive powers.'); end
end
function [x, e, c] = rsdec(y, n, k, varargin)
    [b, ~, at] = rsargs_(y, n, k, varargin); d = double(y.x); if size(d, 2) ~= n, error('comm:rsdec:size', 'The code must have N = %d columns.', n); end, if ~at, d = d(:, [n - k + 1:n, 1:n - k]); end, [w, e] = gfdecode_(d.', n - k, y.m, y.prim_poly, b, false); w = w.'; x = gf(w(:, 1:k), y.m, y.prim_poly); if ~at, w = w(:, [k + 1:n, 1:k]); end, c = gf(w, y.m, y.prim_poly);
end
function [g, t] = bchgenpoly(n, k, prim)
    m = blockfield_(n, k); if nargin < 3 || isempty(prim), prim = gfprim_(m); end, e = gftab_(m, prim); g = 1; have = false(1, n); t = 0; top = 1;
    while true
        if ~have(mod(top, n) + 1), if numel(g) - 1 >= n - k, break, end, j = mod(top, n); c = []; while ~any(c == j), c(end+1) = j; j = mod(2 * j, n); end, have(c + 1) = true; p = 1; for r = e(c + 1), p = bitxor([p, 0], [0, gfmul_(p, r, m, prim)]); end, g = mod(conv(g, p), 2); end, top = top + 1; if top > n, break, end
    end
    t = floor((top - 1) / 2); if numel(g) - 1 ~= n - k, error('comm:bchgenpoly:size', 'There is no BCH code with N = %d and K = %d.', n, k); end, g = gf(g, 1);
end
function y = bchenc(x, n, k, at), if nargin < 4, at = 'end'; end, d = bchwords_(x, k); g = bchgenpoly(n, k); c = gfparity_(d, double(g.x), 1, 3); if strcmpi(at, 'end'), d = [d, c]; else, d = [c, d]; end, y = gf(d, 1); end
function d = bchwords_(x, k), if ~isa(x, 'gf') || x.m ~= 1, error('comm:bch:type', 'The data must be a binary Galois array; use gf(x).'); end, d = double(x.x); if size(d, 2) ~= k, error('comm:bch:size', 'The data must have %d columns.', k); end, end
function [x, e, c] = bchdec(y, n, k, at)
    if nargin < 4, at = 'end'; end, at = strcmpi(at, 'end'); d = bchwords_(y, n); [~, t] = bchgenpoly(n, k); if ~at, d = d(:, [n - k + 1:n, 1:n - k]); end, m = log2(n + 1); [w, e] = gfdecode_(d.', 2 * t, m, gfprim_(m), 1, true); w = w.'; x = gf(w(:, 1:k), 1); if ~at, w = w(:, [k + 1:n, 1:k]); end, c = gf(w, 1);
end
function T = bchnumerr(n), T = []; m = blockfield_(n, 1); g = 0; for k = n - 1:-1:1, try, [~, t] = bchgenpoly(n, k); T(end+1, :) = [n k t]; catch, end, end, end
function [h, g, n, k] = hammgen(m, p)
    if nargin < 2, p = gfprim_(m); elseif ~isscalar(p), p = polyval(fliplr(p), 2); end, if m < 2, error('comm:hammgen:order', 'M must be at least 2.'); end, n = 2 ^ m - 1; k = n - m; e = gftab_(m, p); h = mod(floor(e ./ 2 .^ (0:m - 1).'), 2); g = gen2par(h);
end
function h = gen2par(g)
    [k, n] = size(g); commbits_(g); if isequal(g(:, 1:k), eye(k)), h = [g(:, k + 1:n).', eye(n - k)]; elseif isequal(g(:, n - k + 1:n), eye(k)), h = [eye(n - k), g(:, 1:n - k).']; else, error('comm:gen2par:form', 'The matrix must be in standard form, [I P] or [P I].'); end
end
function T = syndtable(h)
    % The lightest error pattern for every syndrome
    [r, n] = size(h); if r > 14, error('comm:syndtable:size', 'The table would be too large.'); end, w = 2 .^ (r - 1:-1:0); s = w * h; T = zeros(2 ^ r, n); have = false(2 ^ r, 1); have(1) = true; at = 1; P = zeros(1, n);
    while ~all(have), Q = []; for i = 1:size(P, 1), z = find(P(i, :), 1, 'last'); if isempty(z), z = 0; end, for j = z + 1:n, p = P(i, :); p(j) = 1; Q(end+1, :) = p; q = w * mod(h * p.', 2) + 1; if ~have(q), have(q) = true; T(q, :) = p; end, end, end, P = Q; if isempty(P), error('comm:syndtable:rank', 'The rows of the parity-check matrix must be independent.'); end, end
end
function [y, added] = encode(x, n, k, method, g)
    if nargin < 4, method = 'hamming/binary'; end, if nargin < 5, g = []; end, [g, ~] = blockmatrix_(n, k, method, g); commbits_(x); d = double(x); v = isvector(x) && size(x, 2) ~= k; added = 0; if v, added = mod(-numel(d), k); d = reshape([d(:); zeros(added, 1)], k, []).'; elseif size(d, 2) ~= k, error('comm:encode:size', 'The message must have K = %d columns.', k); end, y = mod(d * g, 2); if v, y = reshape(y.', [], 1); if isrow(x), y = y.'; end, end
end
function [g, h] = blockmatrix_(n, k, method, g)
    f = strsplit(lower(char(method)), '/'); if numel(f) > 1 && ~strcmp(f{2}, 'binary'), error('comm:encode:format', 'Only the binary format is supported.'); end
    switch f{1}, case 'hamming', if isempty(g), p = {}; else, p = {g}; end, [h, g, n1, k1] = hammgen(n - k, p{:}); if n1 ~= n || k1 ~= k, error('comm:encode:hamming', 'A Hamming code has N = 2^M - 1 and K = N - M.'); end, case 'linear', if ~isequal(size(g), [k n]), error('comm:encode:linear', 'Give the generator matrix with K rows and N columns.'); end, h = gen2par(g); case 'cyclic', error('comm:encode:cyclic', 'Cyclic codes are not supported by encode and decode; use bchenc and bchdec.'); otherwise, error('comm:encode:method', 'Unknown method ''%s''.', char(method)); end
end
function [x, e, c] = decode(y, n, k, method, g)
    if nargin < 4, method = 'hamming/binary'; end, if nargin < 5, g = []; end, [g, h] = blockmatrix_(n, k, method, g); commbits_(y); d = double(y); v = isvector(y) && size(y, 2) ~= n; if v, if mod(numel(d), n), error('comm:decode:size', 'The length of the code must be a multiple of N = %d.', n); end, d = reshape(d, n, []).'; elseif size(d, 2) ~= n, error('comm:decode:size', 'The code must have N = %d columns.', n); end
    T = syndtable(h); s = 2 .^ (n - k - 1:-1:0) * mod(h * d.', 2) + 1; p = T(s, :); c = mod(d + p, 2); e = sum(p, 2); if isequal(g(:, 1:k), eye(k)), x = c(:, 1:k); else, x = c(:, n - k + 1:n); end, if v, x = reshape(x.', [], 1); c = reshape(c.', [], 1); if isrow(y), x = x.'; c = c.'; end, end
end

% --- cyclic redundancy checks ---
function c = crcConfig(varargin)
    c = struct('Polynomial', 'z^16+z^12+z^5+1', 'InitialConditions', 0, 'DirectMethod', false, 'ReflectInputBytes', false, 'ReflectChecksums', false, 'FinalXOR', 0, 'ChecksumsPerFrame', 1); f = fieldnames(c); for k = 1:2:numel(varargin) - 1, i = find(strcmpi(varargin{k}, f)); if isempty(i), error('comm:crcConfig:option', 'Unknown option ''%s''.', char(varargin{k})); end, c.(f{i}) = varargin{k + 1}; end, c.Polynomial = crcpoly_(c.Polynomial);
end
function b = crcpoly_(p)
    if ischar(p) || isstring(p), p = strrep(char(p), ' ', ''); if strncmpi(p, '0x', 2), b = dec2bin(hex2dec(p(3:end)), 4 * numel(p(3:end))) - '0'; b = [1, b]; else, t = strsplit(p, '+'); e = zeros(1, numel(t)); for k = 1:numel(t), q = t{k}; if strcmp(q, '1'), e(k) = 0; elseif numel(q) == 1, e(k) = 1; else, e(k) = str2double(q(find(q == '^') + 1:end)); end, end, if any(isnan(e)), error('comm:crc:poly', 'The polynomial ''%s'' is not valid.', p); end, b = zeros(1, max(e) + 1); b(max(e) + 1 - e) = 1; end
    else, p = double(p(:)).'; if all(p == 0 | p == 1), b = p; else, b = zeros(1, max(p) + 1); b(max(p) + 1 - p) = 1; end, end, if numel(b) < 2 || b(1) ~= 1, error('comm:crc:poly', 'The polynomial must have a degree of at least 1.'); end
end
function s = crcsum_(x, c)
    p = c.Polynomial; r = numel(p) - 1; f = @(v) reshape(v(:), 1, []) .* ones(1, r); d = x; if c.ReflectInputBytes, if mod(size(d, 1), 8), error('comm:crc:bytes', 'Reflection needs whole bytes.'); end, d = reshape(flipud(reshape(d, 8, [])), size(d)); end, s = crc_(d, p(2:end), f(crcword_(c.InitialConditions, r)), c.DirectMethod); if c.ReflectChecksums, s = flipud(s); end, s = double(s ~= f(crcword_(c.FinalXOR, r)).');
end
function v = crcword_(v, r), if ischar(v) || isstring(v), v = char(v); v = dec2bin(hex2dec(strrep(v, '0x', '')), r) - '0'; end, if ~isscalar(v) && numel(v) ~= r, error('comm:crc:size', 'The register needs %d bits.', r); end, end
function y = crcGenerate(x, c), commbits_(x); n = c.ChecksumsPerFrame; x = double(x); if mod(size(x, 1), n), error('comm:crc:frame', 'The length must be a multiple of the number of checksums.'); end, k = size(x, 2); d = reshape(x, size(x, 1) / n, []); y = reshape([d; crcsum_(d, c)], [], k); end
function [x, e] = crcDetect(y, c), commbits_(y); r = numel(c.Polynomial) - 1; n = c.ChecksumsPerFrame; if mod(size(y, 1), n) || size(y, 1) / n <= r, error('comm:crc:frame', 'The data are too short for the checksums.'); end, k = size(y, 2); d = reshape(double(y), size(y, 1) / n, []); x = d(1:end - r, :); e = reshape(any(crcsum_(x, c) ~= d(end - r + 1:end, :), 1), n, k); x = reshape(x, [], k); if n == 1, e = reshape(e, 1, []); end, end

% --- interleavers ---
function y = intrlv(x, p), y = introws_(x, p, false); end
function y = deintrlv(x, p), y = introws_(x, p, true); end
function y = introws_(x, p, back), r = isrow(x); if r, x = x.'; end, p = double(p(:)); if ~isequal(sort(p), (1:size(x, 1)).'), error('comm:intrlv:elements', 'The permutation must hold each number from 1 to %d once.', size(x, 1)); end, if back, y = x; y(p, :) = x; else, y = x(p, :); end, if r, y = y.'; end, end
function p = randperm_(n, s), g = rng; rng(s); p = randperm(n); rng(g); end
function y = randintrlv(x, s), n = size(x, 1); if isrow(x), n = numel(x); end, y = intrlv(x, randperm_(n, s)); end
function y = randdeintrlv(x, s), n = size(x, 1); if isrow(x), n = numel(x); end, y = deintrlv(x, randperm_(n, s)); end
function y = matintrlv(x, r, c), y = intrlv(x, matperm_(x, r, c)); end
function y = matdeintrlv(x, r, c), y = deintrlv(x, matperm_(x, r, c)); end
function p = matperm_(x, r, c), n = size(x, 1); if isrow(x), n = numel(x); end, if r * c ~= n, error('comm:matintrlv:size', 'The number of rows times columns must be %d.', n); end, p = reshape(reshape(1:n, c, r).', [], 1); end
function [y, s] = convintrlv(x, n, d, s), if nargin < 4, s = []; end, [y, s] = convlines_(x, (0:n - 1) * d, s); end
function [y, s] = convdeintrlv(x, n, d, s), if nargin < 4, s = []; end, [y, s] = convlines_(x, (n - 1:-1:0) * d, s); end
function [y, s] = convlines_(x, d, s)
    % Shift registers with delays d take turns
    n = numel(d); if isempty(s), s = struct('value', {arrayfun(@(k) zeros(k, 1), d, 'UniformOutput', false)}, 'index', 0); end, y = x; i = mod(s.index + (0:numel(x) - 1), n) + 1; for k = 1:n, j = find(i == k); q = [s.value{k}; reshape(x(j), [], 1)]; y(j) = q(1:numel(j)); s.value{k} = q(numel(j) + 1:end); end, s.index = mod(s.index + numel(x), n);
end

% --- OFDM, pulse shapes ---
function y = ofdmmod(x, n, cp, nulls, pilots, p)
    if nargin < 4, nulls = []; end, if nargin < 5, pilots = []; end, nulls = double(nulls(:)); pilots = double(pilots(:)); d = ofdmdata_(n, nulls, pilots); if size(x, 1) ~= numel(d), error('comm:ofdmmod:size', 'The data must have %d rows.', numel(d)); end, [~, s, t] = size(x); cp = ofdmcp_(cp, n, s); g = zeros(n, s, t); g(d, :, :) = x; if ~isempty(pilots), if nargin < 6 || size(p, 1) ~= numel(pilots) || size(p, 2) ~= s, error('comm:ofdmmod:pilots', 'The pilots must have %d rows and %d columns.', numel(pilots), s); end, g(pilots, :, :) = p; end
    z = ifft(ifftshift(g, 1), n, 1); y = zeros(0, t); for k = 1:s, q = reshape(z(:, k, :), n, t); y = [y; q(n - cp(k) + 1:n, :); q]; end
end
function d = ofdmdata_(n, nulls, pilots), if ~isscalar(n) || n < 8 || n ~= round(n), error('comm:ofdm:length', 'The length of the transform must be a whole number of at least 8.'); end, u = [nulls; pilots]; if any(u < 1 | u > n | u ~= round(u)) || numel(unique(u)) ~= numel(u), error('comm:ofdm:index', 'The indices of null and pilot subcarriers must be different whole numbers from 1 to %d.', n); end, d = setdiff((1:n).', u); end
function cp = ofdmcp_(cp, n, s), cp = double(cp(:)).'; if isscalar(cp), cp = repmat(cp, 1, s); end, if numel(cp) ~= s || any(cp < 0 | cp > n | cp ~= round(cp)), error('comm:ofdm:prefix', 'The lengths of the cyclic prefix must be whole numbers from 0 to %d, one or one for each symbol.', n); end, end
function [x, p] = ofdmdemod(y, n, cp, off, nulls, pilots)
    if nargin < 4 || isempty(off), off = cp; end, if nargin < 5, nulls = []; end, if nargin < 6, pilots = []; end, d = ofdmdata_(n, double(nulls(:)), double(pilots(:))); L = size(y, 1); if isscalar(cp), s = L / (n + cp); else, s = numel(cp); end, if s ~= round(s), error('comm:ofdmdemod:size', 'The length of the signal must be a multiple of %d.', n + cp(1)); end, cp = ofdmcp_(cp, n, s); off = ofdmcp_(off, n, s); if any(off > cp), error('comm:ofdmdemod:offset', 'The offset must not exceed the cyclic prefix.'); end, if sum(cp + n) ~= L, error('comm:ofdmdemod:size', 'The length of the signal does not fit the symbols.'); end
    t = size(y, 2); g = zeros(n, s, t); at = 0; for k = 1:s, q = y(at + off(k) + (1:n), :); g(:, k, :) = reshape(circshift(q, off(k) - cp(k), 1), n, 1, t); at = at + cp(k) + n; end, g = fftshift(fft(g, n, 1), 1); x = g(d, :, :); p = g(double(pilots(:)), :, :);
end
function b = rcosdesign(beta, span, sps, shape)
    if nargin < 4, shape = 'sqrt'; end, if ~isscalar(beta) || beta < 0 || beta > 1, error('signal:rcosdesign:beta', 'The rolloff must be from 0 to 1.'); end, if any([span sps] < 1 | [span sps] ~= round([span sps])) || mod(span * sps, 2), error('signal:rcosdesign:span', 'The span and the samples per symbol must be positive whole numbers with an even product.'); end
    t = (-span * sps / 2:span * sps / 2) / sps; switch lower(char(shape))
        case 'normal', b = sinc(t); d = 1 - (2 * beta * t) .^ 2; k = abs(d) > 1e-10; b(k) = b(k) .* cos(pi * beta * t(k)) ./ d(k); if any(~k), b(~k) = pi / 4 * sinc(1 / (2 * beta)); end
        case 'sqrt', d = pi * t .* (1 - (4 * beta * t) .^ 2); k = abs(d) > 1e-10; b = zeros(size(t)); b(k) = (sin(pi * t(k) * (1 - beta)) + 4 * beta * t(k) .* cos(pi * t(k) * (1 + beta))) ./ d(k); b(t == 0) = 1 - beta + 4 * beta / pi; k = ~k & t ~= 0; b(k) = beta / sqrt(2) * ((1 + 2 / pi) * sin(pi / (4 * beta)) + (1 - 2 / pi) * cos(pi / (4 * beta))); otherwise, error('signal:rcosdesign:shape', 'The shape must be ''normal'' or ''sqrt''.'); end, b = b / norm(b);
end
function h = gaussdesign(bt, span, sps), if nargin < 2, span = 3; end, if nargin < 3, sps = 2; end, t = linspace(-span / 2, span / 2, span * sps + 1); a = sqrt(log(2) / 2) / bt; h = sqrt(pi) / a * exp(-(t * pi / a) .^ 2); h = h / sum(h); end
function y = rectpulse(x, n), if isrow(x), y = repelem(x, n); else, y = repelem(x, n, 1); end, end
function y = intdump(x, n), r = isrow(x); if r, x = x.'; end, if mod(size(x, 1), n), error('comm:intdump:size', 'The length must be a multiple of %d.', n); end, y = reshape(mean(reshape(x, n, []), 1), [], size(x, 2)); if r, y = y.'; end, end

% --- plots, error rates, small helpers ---
function varargout = scatterplot(x, n, offset, style), if nargin < 2 || isempty(n), n = 1; end, if nargin < 3 || isempty(offset), offset = 0; end, if nargin < 4, style = '.'; end, x = x(:); x = x(offset + 1:n:end); h = figure; plot(real(x), imag(x), style); axis equal; grid on; xlabel('In-Phase'); ylabel('Quadrature'); title('Scatter plot'); if nargout, varargout{1} = h; end, end
function varargout = eyediagram(x, n, period, offset)
    if nargin < 3, period = 1; end, if nargin < 4, offset = 0; end, if n < 2 || n ~= round(n), error('comm:eyediagram:n', 'The number of samples per trace must be a whole number above 1.'); end, x = x(:); x = x(offset + 1:end); m = floor((numel(x) - 1) / n); if m < 1, error('comm:eyediagram:length', 'The signal is shorter than a trace.'); end, i = (0:n).' + (1:n:m * n); t = (-n / 2:n / 2).' / n * period; h = figure; if isreal(x), plot(t, x(i), 'b'); xlabel('Time'); ylabel('Amplitude'); title('Eye Diagram'); else, subplot(2, 1, 1); plot(t, real(x(i)), 'b'); ylabel('Amplitude'); title('Eye Diagram for In-Phase Signal'); subplot(2, 1, 2); plot(t, imag(x(i)), 'b'); xlabel('Time'); ylabel('Amplitude'); title('Eye Diagram for Quadrature Signal'); end, if nargout, varargout{1} = h; end
end
function y = qfunc(x), y = erfc(x / sqrt(2)) / 2; end
function x = qfuncinv(y), x = sqrt(2) * erfcinv(2 * y); end
function e = randerr(m, n, k), if nargin < 2, n = m; end, if nargin < 3, k = 1; end, e = zeros(m, n); for i = 1:m, c = k(1, randi(size(k, 2))); if size(k, 1) > 1, c = k(1, find(rand <= cumsum(k(2, :)) / sum(k(2, :)), 1)); end, e(i, randperm(n, c)) = 1; end, end
function y = randsrc(m, n, a), if nargin < 2, n = m; end, if nargin < 3, a = [-1 1]; end, p = ones(1, size(a, 2)); if size(a, 1) > 1, p = a(2, :); end, c = cumsum(p) / sum(p); y = reshape(a(1, sum(rand(m * n, 1) > c, 2) + 1), m, n); end
function y = convertSNR(x, from, varargin)
    to = 'snr'; if ~isempty(varargin) && any(strcmpi(varargin{1}, {'snr', 'ebno', 'esno'})), to = varargin{1}; varargin(1) = []; end, o = testopts_(struct('samplespersymbol', 1, 'bitspersymbol', 1, 'codingrate', 1), varargin); g = @(k) 10 * log10([o.bitspersymbol * o.codingrate, 1, o.samplespersymbol](strcmpi(k, {'ebno', 'esno', 'snr'}))); if isempty(g(from)), error('comm:convertSNR:mode', 'The kinds are ''ebno'', ''esno'' and ''snr''.'); end, y = x + g(from) - g(to);
end
function y = frequencyOffset(x, fs, f), t = (0:size(x, 1) - 1).' / fs; y = x .* exp(2i * pi * t * f(:).'); end
function b = berfading(g, kind, m, L, varargin)
    % Average over the fading with the moment generating function; Gray coding, neighbours only for M > 4
    s = 10 .^ (g / 10); k = log2(m); kind = lower(char(kind)); if any(strcmp(kind, {'dpsk', 'fsk'})), error('comm:berfading:type', 'Only ''psk'', ''qam'' and ''pam'' are supported.'); end, if k ~= round(k) || k < 1, error('comm:berfading:order', 'The order must be a power of 2.'); end, K = 0; if ~isempty(varargin), K = varargin{1}; end, M = @(z) ((1 + K) ./ (1 + K + z) .* exp(-K * z ./ (1 + K + z))) .^ L; q = @(c, w) integral(@(t) M(c ./ sin(t) .^ 2), 0, w) / pi; b = zeros(size(s));
    for i = 1:numel(s), r = s(i) / 1; switch kind
        case 'psk', if m <= 4, b(i) = q(r, pi / 2); else, b(i) = q(k * r * sin(pi / m) ^ 2, (m - 1) * pi / m) / k; end
        case {'pam', 'qam'}, n = m; c = 3 * k * r / (m ^ 2 - 1); if kind(1) == 'q', if mod(k, 2), error('comm:berfading:order', 'The order must be a square power of 2.'); end, n = sqrt(m); c = 3 * k * r / (2 * (m - 1)); end, h = log2(n); for u = 1:h, for j = 0:(1 - 2 ^ -u) * n - 1, w = (-1) ^ floor(j * 2 ^ (u - 1) / n) * (2 ^ (u - 1) - floor(j * 2 ^ (u - 1) / n + 1 / 2)); b(i) = b(i) + 2 * w * q((2 * j + 1) ^ 2 * c, pi / 2); end, end, b(i) = b(i) / (n * h);
        otherwise, error('comm:berfading:type', 'Unknown modulation ''%s''.', kind); end, end
end
