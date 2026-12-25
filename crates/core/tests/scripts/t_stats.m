% Statistics and special functions against scipy, documented results and closed forms.

% special functions
near([gammainc(2, 3), gammainc(2, 3, 'upper')], [0.323323583816936 0.676676416183064]); near(gammaincinv(gammainc(2, 3), 3), 2);
near(betainc(.3, 2, 5), 0.579825); near(betaincinv(0.579825, 2, 5), .3); near(psi([1 .5]), [-0.577215664901533 -1.96351002602142]); near(psi(1, 1), pi ^ 2 / 6); near(expint(1), 0.219383934395520);
near([besselj(0, 1) besselj(1.5, 2) bessely(0, 1) besseli(1, 1) besselk(0, 1)], [0.765197686557967 0.491293778687163 0.088256964215677 0.565159103992485 0.421024438240708]);
[k, e] = ellipke([0 .5]); near([k e], [pi / 2 1.85407467730137 pi / 2 1.35064388104768]); near(legendre(2, [0 .5]), [-.5 0 3 -.125 -1.29903810567666 2.25]); near(airy([0 1]), [0.355028053887817 0.135292416312881]);
near([erf(Inf) erfc(-Inf) erfcinv(.5)], [1 2 0.476936276204470]); assert(strcmp(sprintf('%s|%s', NaN, Inf), 'NaN|Inf'));

% distributions: density, probability, inverse
near([normpdf(2.5, 1, 2) normcdf(2.5, 1, 2) norminv(0.05, 1, 2) norminv(0.999, 1, 2)], [0.1505687160774 0.7733726476231 -2.289707253903 7.180464612336]);
near([unifpdf(0.5, -1, 3) unifcdf(0.5, -1, 3) unifinv(0.05, -1, 3) unifinv(0.999, -1, 3)], [0.25 0.375 -0.8 2.996]);
near([exppdf(1.5, 2) expcdf(1.5, 2) expinv(0.05, 2) expinv(0.999, 2)], [0.2361832763705 0.527633447259 0.1025865887751 13.81551055796]);
near([tpdf(-1.2, 3.5) tcdf(-1.2, 3.5) tinv(0.05, 3.5) tinv(0.999, 3.5)], [0.1712160777925 0.1525072426889 -2.22243349365 8.315567604516]);
near([chi2pdf(3, 4) chi2cdf(3, 4) chi2inv(0.05, 4) chi2inv(0.999, 4)], [0.1673476201113 0.4421745996289 0.7107230213973 18.4668269529]);
near([fpdf(1.7, 5, 10) fcdf(1.7, 5, 10) finv(0.05, 5, 10) finv(0.999, 5, 10)], [0.2278220739608 0.7779194019165 0.2111904287823 10.4807224681]);
near([gampdf(4, 2.5, 2) gamcdf(4, 2.5, 2) gaminv(0.05, 2.5, 2) gaminv(0.999, 2.5, 2)], [0.1439759107018 0.4505840486472 1.145476226062 20.51500565243]);
near([betapdf(0.3, 2, 3) betacdf(0.3, 2, 3) betainv(0.05, 2, 3) betainv(0.999, 2, 3)], [1.764 0.3483 0.09761146288641 0.9359618608972]);
near([lognpdf(2, 0.5, 1.5) logncdf(2, 0.5, 1.5) logninv(0.05, 0.5, 1.5) logninv(0.999, 0.5, 1.5)], [0.1318828820994 0.5512281153064 0.1398366336229 169.9235209825]);
near([wblpdf(1, 2, 0.7) wblcdf(1, 2, 0.7) wblinv(0.05, 2, 0.7) wblinv(0.999, 2, 0.7)], [0.2328291917192 0.4596683745268 0.02872495880111 31.62880414589]);
near([raylpdf(1.5, 2) raylcdf(1.5, 2) raylinv(0.05, 2) raylinv(0.999, 2)], [0.2830648507459 0.245160398011 0.6405828245437 7.4338443777]);
near([evpdf(0.5, 1, 2) evcdf(0.5, 1, 2) evinv(0.05, 1, 2) evinv(0.999, 1, 2)], [0.1787176730861 0.5410439306923 -4.940390498084 4.865289467832]);
near([binopdf(4, 10, 0.3) binocdf(4, 10, 0.3) binocdf(4, 10, 0.3, 'upper') binoinv(0.7, 10, 0.3)], [0.200120949 0.8497316674 0.1502683326 4]);
near([poisspdf(3, 4) poisscdf(3, 4) poisscdf(3, 4, 'upper') poissinv(0.7, 4)], [0.1953668148132 0.4334701203667 0.5665298796333 5]);
near([geopdf(2, 0.2) geocdf(2, 0.2) geocdf(2, 0.2, 'upper') geoinv(0.7, 0.2)], [0.128 0.488 0.512 5]);
near([nbinpdf(2, 3, 0.4) nbincdf(2, 3, 0.4) nbincdf(2, 3, 0.4, 'upper') nbininv(0.7, 3, 0.4)], [0.13824 0.31744 0.68256 6]);
near([hygepdf(2, 20, 7, 5) hygecdf(2, 20, 7, 5) hygecdf(2, 20, 7, 5, 'upper') hygeinv(0.7, 20, 7, 5)], [0.3873839009288 0.7932146542828 0.2067853457172 2]);
near([unidpdf(2, 6) unidcdf(2, 6) unidcdf(2, 6, 'upper') unidinv(0.7, 6)], [0.1666666666667 0.3333333333333 0.6666666666667 5]);
near(tcdf(-40, 1e6) < 1e-300, true); near(normcdf(10, 0, 1, 'upper'), 7.61985302416047e-24, 1e-33); near(mvnpdf([0 0], [0 0], eye(2)), 1 / (2 * pi));
assert(isnan(normpdf(0, 0, -1)) && isequal(binoinv([0 .5 1], 10, .5), [0 5 10]) && isequal(poisspdf([-1 .5], 2), [0 0]) && poissinv(1, 3) == Inf);
near(cdf('Normal', 1, 0, 1), normcdf(1)); near(pdf('Poisson', 2, 3), poisspdf(2, 3)); near(icdf('t', .975, 10), tinv(.975, 10));
[m, v] = gamstat(2, 3); assert(m == 6 && v == 18); [m, v] = binostat(10, .2); near([m v], [2 1.6]);
rng(1); n = 20000;
for d = {{'norm', 1, 2}, {'exp', 3}, {'gam', .4, 2}, {'gam', 6, .5}, {'beta', 2, 5}, {'bino', 20, .3}, {'poiss', 6}, {'t', 8}, {'f', 5, 12}, {'wbl', 2, 1.5}, {'nbin', 3, .4}, {'hyge', 50, 20, 10}}
    q = d{1}; r = random(q{:}, n, 1); s = str2func([strrep(q{1}, 'poiss', 'pois'), 'stat']); [m, v] = s(q{2:end}); assert(abs(mean(r) - m) < 5 * sqrt(v / n) && abs(var(r) / v - 1) < 0.2);
end
assert(isequal(size(normrnd(0, 1, [2 3])), [2 3]) && isequal(size(exprnd([1 2 3])), [1 3])); near(cov(mvnrnd([1 2], [4 1; 1 9], n)), [4 1 1 9], 0.2);

% distribution objects and fits
pd = makedist('Normal', 'mu', 75, 'sigma', 10); near([pd.mu mean(pd) std(pd) cdf(pd, 85) icdf(pd, .5)], [75 75 10 normcdf(1) 75]); assert(contains(evalc('pd'), 'Normal distribution'));
t = truncate(makedist('Normal'), 0, Inf); near([mean(t) var(t)], [sqrt(2 / pi) 1 - 2 / pi]);
x = [2.1 3.4 1.9 5.6 4.4 3.8 2.7 4.9 3.1 4.0]'; f = fitdist(x, 'Normal'); near([f.mu f.sigma], [mean(x) std(x)]); [m, s, mc] = normfit(x); near(mc, m + [-1 1] * tinv(.975, 9) * s / sqrt(10));
near(gamfit(x), [9.519914728642 0.377104214987], 1e-5); near(wblfit(x), [3.996655383397 3.542071451862], 1e-5);
near(mle(x), [mean(x) std(x, 1)]); near(mle(x, 'pdf', @(x, m) exppdf(x, m), 'start', 1), mean(x), 1e-6); [p, ci] = binofit(3, 10); near([p ci], [.3 0.0667395111777345 0.652452850059997]);

% tests
y = [3.3 2.9 5.0 4.8 6.1 4.6 3.9 5.5 5.2]';
[h, p, ci, s] = ttest(x, 3); near([p; ci; s.tstat; s.df], [0.1517035358269 2.737920802013 4.442079197987 1.566371681416 9]);
[h, p, ci, s] = ttest2(x, y); near([p; ci; s.tstat], [0.06980025128841 -2.087992193388 0.09021441561067 -1.935051826209]);
[h, p, ci, s] = ttest2(x, y, 'Vartype', 'unequal'); near([p; s.df], [0.06794773191518 16.99181015467]);
[h, p, ci, s] = vartest2(x, y); near([p s.fstat], [0.7170684105424 1.306291560102]);
near(ranksum(x, y, 'method', 'exact'), 0.0947195219641); near(ranksum(x, y, 'method', 'approximate'), 0.09416637543788);
near(signrank(x(1:9), y), 0.03125);
[h, p, d] = kstest((x - 3) / 1.2); near([p d], [0.496718576018 0.2475074624531]); [h, p, d] = kstest2(x, y); near(d, 0.4666666666667);
near(kruskalwallis([x; y], [ones(5, 1); 2 * ones(5, 1); 3 * ones(9, 1)], 'off'), 0.2295627314069);
[h, p, ci, z] = ztest(x, 3, 1); near(p, 2 * normcdf(-abs(z))); assert(ttest([1 2 3 4], 0) == 1 && islogical(kstest(x)));
[p, tbl, st] = anova1([1 2 3; 2 3 4; 3 4 8], {'a', 'b', 'c'}, 'off'); near(tbl{2, 5}, 27 / 9 / ((2 + 2 + 14) / 6) * (sum(([2 3 5] - 10 / 3) .^ 2) * 3 / 2) / 3); assert(isequal(st.means, [2 3 5]));
p = anova2([1 2; 2 4; 3 5; 4 7], 2, 'off'); near(p(3), 0.5, 1); [h, p, s] = chi2gof([1 2 3], 'Ctrs', 1:3, 'Frequency', [10 20 30], 'Expected', [15 20 25]); near(s.chi2stat, 25 / 15 + 1);

% description and data
near([skewness([1 2 6]) kurtosis([1 2 6]) geomean([1 4]) harmmean([1 4]) mad([1 2 3 10]) mad([1 2 3 10], 1) moment([1 2 3 4], 2)], [6 / (14 / 3) ^ 1.5, 1.5 2 1.6 3 1 1.25], 1e-8);
near(trimmean([1:9 100], 20), 5.5); near([nanmean([1 NaN 3]) nanstd([1 NaN 3]) nanmedian([1 NaN 5]) iqr(1:10)], [2 sqrt(2) 3 5]); [z, m, s] = zscore([1 2 3]); near(z, [-1 0 1]); near(normalize([1 2 3], 'range'), [0 .5 1]);
near(corr([1 2 3 4]', [2 4 6 9]'), 0.994376712684369); near(corr([1 2 3 4]', [1 4 9 16]', 'Type', 'Spearman'), 1); [r, p] = corrcoef([1 2 3 4], [2 4 6 9]); near(p(1, 2), 1 - r(1, 2), 1e-8);
assert(isequal(tiedrank([3 1 3 2]), [3.5 1 3.5 2]) && isequal(tabulate([1 2 2]), [1 1 100/3; 2 2 200/3])); [t, c, p] = crosstab([1 1 2 2], [1 2 1 1]); assert(isequal(t, [1 1; 2 0])); near(c, 4 / 3);
[f, v] = ecdf([3 1 1]); near(f, [0 2/3 1]); assert(isequal(v, [1; 1; 3])); near(ksdensity(0, 0, 'Bandwidth', 1), normpdf(0)); [m, n] = grpstats([1 2 3 4]', [1 1 2 2]', {'mean', 'numel'}); assert(isequal([m n], [1.5 2; 3.5 2]));
assert(isequal(isoutlier([1 2 3 2 1 50 2]), logical([0 0 0 0 0 1 0])) && isequal(rmoutliers([1 2 3 2 1 50 2]), [1 2 3 2 1 2])); near(filloutliers([1 2 3 2 1 50 2], 'linear'), [1 2 3 2 1 1.5 2]);
near(movmedian([1 9 2 3], 3), [5 2 3 2.5]); near(movmean(1:4, 3), [1.5 2 3 3.5]); near(movmax([1 3 2], 3), [3 3 3]); near(movstd([1 2 4], 3), [sqrt(.5) std([1 2 4]) sqrt(2)]); near(smooth([1 5 2 8 3])', [1 8/3 3.8 13/3 3]);
near(smoothdata([1 5 2 8 3 9 4], 'movmean', 3), movmean([1 5 2 8 3 9 4], 3)); near(smoothdata((1:20) .^ 2, 'loess', 7), (1:20) .^ 2); near(fillmissing([1 NaN 3 NaN], 'previous'), [1 1 3 3]); near(fillmissing([1 NaN 3], 'linear'), [1 2 3]);

% regression
X = (1:10)'; y = [2.1 3.9 6.2 7.8 10.1 12.2 13.8 16.1 18 20.2]'; [b, bi, r, ri, st] = regress(y, [ones(10, 1) X]); near(b, polyfit(X, y, 1)([2 1])); near(st(1), corr(X, y) ^ 2);
m = fitlm(X, y); near(m.Coefficients.Estimate, b, 1e-7); near(m.Rsquared.Ordinary, st(1)); near(coefCI(m), bi); near(predict(m, 11), b(1) + 11 * b(2)); near([m.RMSE ^ 2 m.DFE], [st(4) 8]);
t = evalc('m'); assert(contains(t, 'y ~ 1 + x1') && contains(t, 'R-squared: 0.999') && contains(t, '(Intercept)')); m = fitlm([X sin(X)], y .^ 2, 'quadratic'); assert(numel(m.CoefficientNames) == 6);
[b, ~, s] = glmfit((1:8)', [0 0 1 0 1 0 1 1]', 'binomial'); near(b, [-2.6734 0.5941], 1e-4); near(sum(s.resid), 0); near(robustfit((1:10)', [2 * (1:9), 100]'), [0 2], 1e-4);

% multivariate
near(pdist([0 0; 3 4; 0 4]), [5 4 3]); near(squareform([5 4 3]), [0 5 4; 5 0 3; 4 3 0]); near(pdist2([0 0], [1 1; 3 4], 'cityblock'), [2 7]); near(pdist([1 0; 0 1], 'cosine'), 1); [i, d] = knnsearch([1 1; 2 2; 5 5], [1.2 1; 4 4], 'K', 2); assert(isequal(i, [1 2; 3 2]));
A = [randn(50, 2); randn(50, 2) + 8]; [id, C, sd] = kmeans(A, 2, 'Replicates', 3); assert(isequal(sort(accumarray(id, 1)), [50; 50])); near(sum(sd), sum(sum((A - C(id, :)) .^ 2)));
[c, s, l, ~, ex, mu] = pca(A); near(s * c' + mu, A); near(l, sort(eig(cov(A)), 'descend')); near(sum(ex), 100); near(mahal(A, A), sum((zscore(s)) .^ 2, 2), 1e-7);
Z = linkage([1; 2; 4; 8]); near(Z, [1 2 1; 3 5 2; 4 6 4]); assert(numel(unique(cluster(Z, 'maxclust', 2))) == 2); near(pdist(cmdscale(pdist([0 0; 3 0; 0 4]))), [3 4 5]); near(cophenet(linkage([1; 2; 4; 8]), pdist([1; 2; 4; 8])), 0.898518905795116);
assert(numel(unique(randsample(10, 10))) == 10 && isequal(size(bootstrp(20, @mean, X)), [20 1]) && fails(@() randsample(3, 5)) && fails(@() makedist('foo')) && fails(@() pdf('foo', 1)));
boxplot(A); histfit(x); normplot(x); qqplot(x); ksdensity(x); cdfplot(x); scatter(X, y); lsline; gscatter(X, y, X > 5); dendrogram(Z); plot(m); close all

% models of tables
x = (1:9)'; y = 2 * x + 1 + repmat([1; -1; 0], 3, 1); m = fitlm(x, y); q = [ones(9, 1) x] \ y; assert(istable(m.Coefficients) && max(abs(m.Coefficients.Estimate - q)) < 1e-12)
m = fitlm(table(x, y), 'y ~ x'); assert(max(abs(m.Coefficients.Estimate - q)) < 1e-12)

function near(a, b, tol)
    if nargin < 3, tol = 1e-9; end
    a = double(a(:)); b = double(b(:));
    if numel(a) ~= numel(b) || ~all(abs(a - b) <= tol * max(1, abs(b))), disp(a.'), disp(b.'), error('Values differ.'); end
end
function t = fails(f)
    t = false;
    try, f(); catch, t = true; end
end
