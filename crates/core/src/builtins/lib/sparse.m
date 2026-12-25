% Sparse matrices: creation and iterative solvers.
function s = speye(m, n)
    if nargin == 0, m = 1; n = 1; elseif nargin < 2, if numel(m) > 1, n = m(2); m = m(1); else, n = m; end, end
    k = (1:min(m, n)).';
    s = sparse(k, k, ones(numel(k), 1), m, n);
end
function s = spalloc(m, n, nz), s = sparse(m, n); end
function v = nonzeros(a)
    a = a(:);
    v = a(a ~= 0);
end
function s = spones(a), s = sparse(double(a ~= 0)); end
function s = spfun(f, a)
    [i, j, v] = find(sparse(a));
    s = sparse(i, j, f(v), size(a, 1), size(a, 2));
end
function s = sprand(m, n, d)
    if nargin == 1
        [i, j] = find(m);
        s = sparse(i, j, rand(numel(i), 1), size(m, 1), size(m, 2));
        return
    end
    k = unique(ceil(rand(round(d * m * n), 1) * m * n));
    s = sparse(mod(k - 1, m) + 1, ceil(k / m), rand(numel(k), 1), m, n);
end
function s = sprandn(m, n, d)
    k = unique(ceil(rand(round(d * m * n), 1) * m * n));
    s = sparse(mod(k - 1, m) + 1, ceil(k / m), randn(numel(k), 1), m, n);
end
function s = sprandsym(n, d)
    s = sprandn(n, n, d / 2);
    s = s + s.';
end
function varargout = spdiags(b, d, m, n)
    if nargin == 1 || (nargin == 2 && ~issparse(d) && isvector(d) && nargout < 2 && issparse(b))
        % Extract diagonals.
        [r, c] = size(b);
        [i, j, v] = find(b);
        i = i(:); j = j(:); v = v(:);
        if nargin == 1, d = unique(j - i); end
        d = d(:);
        out = zeros(min(r, c), numel(d));
        for k = 1:numel(d)
            on = j - i == d(k);
            if r >= c, p = j(on); else, p = i(on); end
            out(p, k) = v(on);
        end
        varargout = {out, d};
        return
    end
    if nargin == 3
        % spdiags(B, d, A) replaces diagonals of A.
        a = sparse(m); [m, n] = size(a);
        [i, j, v] = find(a);
        keep = ~ismember(j - i, d);
        i = i(keep); j = j(keep); v = v(keep);
        i = i(:); j = j(:); v = v(:);
    else
        i = zeros(0, 1); j = i; v = i;
    end
    d = d(:);
    for k = 1:numel(d)
        q = (max(1, 1 + d(k)):min(n, m + d(k))).';
        if m >= n, w = b(q, k); else, w = b(q - d(k), k); end
        i = [i; q - d(k)]; j = [j; q]; v = [v; full(w)];
    end
    varargout = {sparse(i, j, v, m, n)};
end
function spy(a, varargin)
    [i, j] = find(a);
    plot(j, i, '.', 'MarkerSize', 6);
    set(gca, 'YDir', 'reverse');
    axis([0 size(a, 2) + 1 0 size(a, 1) + 1]);
    xlabel(sprintf('nz = %d', nnz(a)));
end
function y = apply_(a, x), if isa(a, 'function_handle'), y = a(x); else, y = a * x; end, end
function y = precond_(m1, m2, x)
    y = x;
    if ~isempty(m1), if isa(m1, 'function_handle'), y = m1(y); else, y = m1 \ y; end, end
    if ~isempty(m2), if isa(m2, 'function_handle'), y = m2(y); else, y = m2 \ y; end, end
end
function report_(name, flag, nargs, it, rr)
    if nargs > 1, return, end
    if flag == 0
        fprintf('%s converged at iteration %d to a solution with relative residual %.2g.\n', name, it, rr);
    else
        fprintf('%s stopped at iteration %d without converging to the desired tolerance. The iterate returned has relative residual %.2g.\n', name, it, rr);
    end
end
function [x, flag, relres, iter, resvec] = pcg(a, b, tol, maxit, m1, m2, x0)
    if nargin < 3 || isempty(tol), tol = 1e-6; end
    if nargin < 4 || isempty(maxit), maxit = min(numel(b), 20); end
    if nargin < 5, m1 = []; end
    if nargin < 6, m2 = []; end
    if nargin < 7 || isempty(x0), x0 = zeros(size(b)); end
    x = x0; nb = norm(b); if nb == 0, nb = 1; end
    r = b - apply_(a, x); z = precond_(m1, m2, r); p = z; rz = r' * z;
    resvec = norm(r); iter = 0; flag = 1;
    if resvec <= tol * nb, flag = 0; end
    while flag && iter < maxit
        q = apply_(a, p); al = rz / (p' * q);
        x = x + al * p; r = r - al * q; iter = iter + 1;
        resvec(end+1, 1) = norm(r);
        if resvec(end) <= tol * nb, flag = 0; break, end
        z = precond_(m1, m2, r); new = r' * z; p = z + new / rz * p; rz = new;
    end
    relres = resvec(end) / nb;
    report_('pcg', flag, nargout, iter, relres);
end
function [x, flag, relres, iter, resvec] = bicgstab(a, b, tol, maxit, m1, m2, x0)
    if nargin < 3 || isempty(tol), tol = 1e-6; end
    if nargin < 4 || isempty(maxit), maxit = min(numel(b), 20); end
    if nargin < 5, m1 = []; end
    if nargin < 6, m2 = []; end
    if nargin < 7 || isempty(x0), x0 = zeros(size(b)); end
    x = x0; nb = norm(b); if nb == 0, nb = 1; end
    r = b - apply_(a, x); rt = r; rho = 1; al = 1; w = 1; v = zeros(size(b)); p = v;
    resvec = norm(r); iter = 0; flag = 1;
    if resvec <= tol * nb, flag = 0; end
    while flag && iter < maxit
        rn = rt' * r; be = rn / rho * al / w; rho = rn;
        p = r + be * (p - w * v);
        ph = precond_(m1, m2, p); v = apply_(a, ph); al = rho / (rt' * v);
        s = r - al * v; sh = precond_(m1, m2, s); t = apply_(a, sh); w = (t' * s) / (t' * t);
        x = x + al * ph + w * sh; r = s - w * t; iter = iter + 1;
        resvec(end+1, 1) = norm(r);
        if resvec(end) <= tol * nb, flag = 0; end
        if ~isfinite(resvec(end)), flag = 4; break, end
    end
    relres = resvec(end) / nb;
    report_('bicgstab', flag, nargout, iter, relres);
end
function [x, flag, relres, iter, resvec] = gmres(a, b, restart, tol, maxit, m1, m2, x0)
    n = numel(b);
    if nargin < 4 || isempty(tol), tol = 1e-6; end
    if nargin < 6, m1 = []; end
    if nargin < 7, m2 = []; end
    if nargin < 8 || isempty(x0), x0 = zeros(size(b)); end
    if nargin < 3 || isempty(restart)
        if nargin < 5 || isempty(maxit), maxit = min(n, 10); end
        restart = maxit; outer = 1;
    else
        if nargin < 5 || isempty(maxit), maxit = min(ceil(n / restart), 10); end
        outer = maxit;
    end
    x = x0; bp = precond_(m1, m2, b); nb = norm(bp); if nb == 0, nb = 1; end
    flag = 1; resvec = []; iter = [0 0];
    for o = 1:outer
        r = precond_(m1, m2, b - apply_(a, x)); be = norm(r);
        if isempty(resvec), resvec = be; end
        if be <= tol * nb, flag = 0; break, end
        V = r / be; H = []; g = be;
        for k = 1:min(restart, n)
            w = precond_(m1, m2, apply_(a, V(:, k)));
            for i = 1:k, H(i, k) = V(:, i)' * w; w = w - H(i, k) * V(:, i); end
            H(k+1, k) = norm(w);
            y = H \ [be; zeros(k, 1)];
            rn = norm([be; zeros(k, 1)] - H * y);
            resvec(end+1, 1) = rn; iter = [o k];
            if rn <= tol * nb, flag = 0; break, end
            V(:, k+1) = w / H(k+1, k);
        end
        x = x + V(:, 1:numel(y)) * y;
        if flag == 0, break, end
    end
    relres = resvec(end) / nb;
    report_('gmres', flag, nargout, iter(end), relres);
end
function varargout = eigs(a, k, which)
    if nargin < 2, k = min(6, size(a, 1)); end
    if nargin < 3, which = 'largestabs'; end
    [v, d] = eig(full(a)); d = diag(d);
    if ischar(which) || isstring(which)
        switch lower(char(which))
            case {'lm', 'largestabs'}, [~, i] = sort(abs(d), 'descend');
            case {'sm', 'smallestabs'}, [~, i] = sort(abs(d));
            case {'la', 'lr', 'largestreal'}, [~, i] = sort(real(d), 'descend');
            case {'sa', 'sr', 'smallestreal'}, [~, i] = sort(real(d));
            otherwise, error('Unknown selection ''%s''.', which);
        end
    else
        [~, i] = sort(abs(d - which));
    end
    i = i(1:min(k, numel(i)));
    if nargout < 2, varargout = {d(i)}; else, varargout = {v(:, i), diag(d(i))}; end
end
function varargout = svds(a, k)
    if nargin < 2, k = min([6 size(a)]); end
    [u, s, v] = svd(full(a), 'econ'); k = min(k, size(s, 1));
    if nargout < 2, d = diag(s); varargout = {d(1:k)}; else, varargout = {u(:, 1:k), s(1:k, 1:k), v(:, 1:k)}; end
end
function c = condest(a), c = cond(full(a), 1); end
