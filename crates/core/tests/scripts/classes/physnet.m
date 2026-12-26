function r = physnet(name, blocks, lines, stop, varargin)
% Build a model with physical blocks and run it. Blocks are rows of kind, name and settings.
% A line is a list of ports: `R+` and `R-` are the first ports on the left and right, `T:R2`
% any other one, a bare name the only one, `>A>B:2` a signal. The result has the time, the
% output and the log of the network.
    if bdIsLoaded(name), close_system(name, 0); end
    new_system(name);
    for k = 1:size(blocks, 1)
        p = blocks{k, 3};
        add_block(blocks{k, 1}, [name '/' blocks{k, 2}], p{:});
    end
    names = blocks(:, 2);
    [~, i] = sort(cellfun(@numel, names), 'descend');
    alt = strjoin(names(i), '|');
    for k = 1:numel(lines)
        if lines{k}(1) == '>'
            n = strsplit(lines{k}(2:end), '>');
            for j = 1:2
                if ~contains(n{j}, ':'), n{j} = [n{j} ':1']; end
            end
            add_line(name, strrep(n{1}, ':', '/'), strrep(n{2}, ':', '/'));
            continue
        end
        t = regexp(lines{k}, ['(' alt ')(\+|-|:[LR]\d)?'], 'tokens');
        for j = 1:numel(t)
            q = t{j};
            if numel(q) < 2, q{2} = ''; end
            switch q{2}
                case '+', c = 'LConn1';
                case '-', c = 'RConn1';
                case ''
                    c = 'LConn1';
                    h = get_param([name '/' q{1}], 'PortHandles');
                    if isempty(h.LConn), c = 'RConn1'; end
                otherwise, c = [q{2}(2) 'Conn' q{2}(3:end)];
            end
            port = [q{1} '/' c];
            if j > 1, add_line(name, first, port); else, first = port; end
        end
    end
    set_param(name, 'StopTime', num2str(stop, 17), 'RelTol', '1e-9', 'AbsTol', '1e-10', 'SaveFormat', 'Array', 'SimscapeLogType', 'all');
    if ~isempty(varargin), set_param(name, varargin{:}); end
    o = sim(name);
    r = struct('t', o.tout, 'y', [], 'log', []);
    f = fieldnames(o);
    if any(strcmp(f, 'yout')), r.y = o.yout; end
    if any(strcmp(f, 'simlog')), r.log = o.simlog; end
end
