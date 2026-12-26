function r = sfroot
% The root of all open models and charts.
r = Simulink.Root;
end
function o = sfthing_(block, id)
% The object with a number in a chart, of the class it has now.
o = feval(['Stateflow.' sfobject_('class', block, id)], block, id);
end
function v = sffind_(all, depth, args)
% Those of a list that fit: 'Name', value; '-isa', class; '-depth', n; '-regexp', name, pattern; '-property', name.
keep = true(numel(all), 1); k = 1; exact = true; join = '-and'; no = false;
while k <= numel(args)
    a = args{k};
    if ~(ischar(a) || isstring(a) && isscalar(a)), error('Stateflow:find', 'Conditions are given as names and values.'); end
    a = char(a); n = 1; t = [];
    switch a
        case '-regexp', exact = false; k = k + 1; continue
        case {'-and', '-or', '-xor'}, join = a; k = k + 1; continue
        case '-not', no = ~no; k = k + 1; continue
        case {'-isa', '-class', '-depth', '-property', '-function'}, n = 2;
        otherwise
            if startsWith(a, '-'), error('Stateflow:find', 'Unknown option ''%s''.', a); end
            n = 2;
    end
    if k + n - 1 > numel(args), error('Stateflow:find', 'A value is missing behind ''%s''.', a); end
    x = args{k + 1}; k = k + n;
    switch a
        case '-depth', keep = keep & depth <= x; continue
        case '-isa', t = cellfun(@(o) isa(o, x), all);
        case '-class', t = cellfun(@(o) strcmp(class(o), x), all);
        case '-property', t = cellfun(@(o) isprop(o, x), all);
        case '-function', t = cellfun(@(o) logical(x(o)), all);
        otherwise, t = cellfun(@(o) sffits_(o, a, x, exact), all);
    end
    t = xor(reshape(t, [], 1), no); no = false;
    switch join
        case '-and', keep = keep & t;
        case '-or', keep = keep | t;
        otherwise, keep = xor(keep, t);
    end
    join = '-and';
end
v = vertcat(all{keep});
end
function tf = sffits_(o, n, x, exact)
tf = isprop(o, n);
if ~tf, return, end
v = get(o, n);
if isa(v, 'Stateflow.Object') || isa(x, 'Stateflow.Object')
    tf = isa(v, 'Stateflow.Object') && isa(x, 'Stateflow.Object') && eq(v, x);
elseif exact || ~ischar(v)
    tf = isequal(v, x) || ischar(v) && isstring(x) && strcmp(v, x);
else
    tf = ~isempty(regexp(v, x, 'once'));
end
end
