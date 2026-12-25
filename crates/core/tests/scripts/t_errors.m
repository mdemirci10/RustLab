% Messages and identifiers programs rely on.
check('undefined_name', 'MATLAB:UndefinedFunction', 'Unrecognized function or variable ''undefined_name''.')
check('[1 2 3] * [4 5 6]', 'MATLAB:innerdim', 'Incorrect dimensions for matrix multiplication.')
check('[1 2] + [1 2 3]', 'MATLAB:sizeDimensionsMustMatch', 'Arrays have incompatible sizes for this operation.')
check('[1 2; 3]', 'MATLAB:catenate:dimensionMismatch', 'Dimensions of arrays being concatenated are not consistent.')
check('x = 1:3; x(0)', 'MATLAB:badsubscript', 'Array indices must be positive integers or logical values.')
check('x = 1:3; x(5)', 'MATLAB:badsubscript', 'Index exceeds the number of array elements. Index must not exceed 3.')
check('x = 1:3; x(1.5)', 'MATLAB:badsubscript', '')
check('s.a = 1; s.b', 'MATLAB:nonExistentField', 'Unrecognized field name "b".')
check('error(''my:id'', ''v=%d'', 3)', 'my:id', 'v=3')
check('assert(false)', 'MATLAB:assertion:failed', 'Assertion failed.')
check('f = @(x) x; f(1, 2)', 'MATLAB:TooManyInputs', 'Too many input arguments.')
check('m = containers.Map(); m(''q'')', 'MATLAB:Containers:Map:NoKey', 'The specified key is not present in this container.')
check('chol([1 2; 2 1])', 'MATLAB:posdef', 'Matrix must be positive definite.')
check('inv([1 2 3])', 'MATLAB:square', 'Matrix must be square.')
check('str2func(3)', '', '')
check('eval(''1 +'')', 'MATLAB:m_', '')
check('needs_arg()', 'MATLAB:minrhs', 'Not enough input arguments.')
check('inf_rec(1)', 'MATLAB:lang:StackOverflow', '')
warning('off', 'a:b'); warning('a:b', 'quiet'); [msg, id] = lastwarn; assert(strcmp(id, 'a:b') && strcmp(msg, 'quiet'))
e = MException('p:q', 'hello %s', 'you'); try, throw(e); catch q, assert(strcmp(q.message, 'hello you')); end

function check(code, id, msg)
    try
        evalc(code);
    catch e
        assert(contains(e.identifier, id), '%s\ngave id %s', code, e.identifier)
        assert(contains(e.message, msg), '%s\ngave message %s', code, e.message)
        return
    end
    error('test:noError', '%s did not fail', code)
end
function r = needs_arg(x), r = x + 1; end
function r = inf_rec(x), r = inf_rec(x + 1); end
