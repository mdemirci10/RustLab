% Statistics and special functions.

% --- special functions ---
function [k, e] = ellipke(m, tol)
    if ~isreal(m) || any(m(:) > 1), error('MATLAB:ellipke:MOutOfRange', 'M must be in the range -Inf < M <= 1.'); end
    a = ones(size(m)); g = sqrt(1 - m); c2 = m; s = m; p = 1;
    for it = 1:60
        b = (a + g) / 2; c = (a - g) / 2; g = sqrt(a .* g); a = b;
        p = 2 * p; c2 = p * c .^ 2; s = s + c2;
        if all(c2(:) <= eps * abs(s(:)) | isnan(c2(:))), break, end
    end
    k = pi ./ (2 * a); e = k .* (1 - s / 2);
    k(m == 1) = Inf; e(m == 1) = 1;
end
