classdef Color
    enumeration
        Red (1, 0, 0)
        Green (0, 1, 0)
        Blue (0, 0, 1)
    end
    properties
        RGB
    end
    methods
        function c = Color(r, g, b), c.RGB = [r g b]; end
        function t = warm(c), t = c == Color.Red; end
    end
end
