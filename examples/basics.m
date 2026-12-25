% Matrices, text, cells, structs and functions in a few lines.
A = [4 -2; 1 1]
b = [2; 1];
x = A \ b
[V, D] = eig(A)

names = {'Ada', 'Grace', 'Alan'};
born = [1815 1906 1912];
for k = 1:numel(names)
    fprintf('%-6s %d\n', names{k}, born(k));
end

people = struct('name', names, 'born', num2cell(born));
early = people([people.born] < 1910);
disp({early.name})

square = @(t) t .^ 2;
fprintf('Area under x^2 on [0, 3]: %.4f\n', integral(square, 0, 3));
fprintf('Mean of squares: %.2f\n', average(square(1:10)));

function m = average(v)
    m = sum(v) / numel(v);
end
