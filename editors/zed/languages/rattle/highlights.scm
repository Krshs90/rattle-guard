(line_comment) @comment
(block_comment) @comment
(string_literal) @string
(char_literal) @string
(integer_literal) @number
(boolean_literal) @boolean
(primitive_type) @type
(type_identifier) @type
(attribute_item) @attribute
(function_item name: (identifier) @function)
(visibility_modifier) @keyword

["fn" "let" "if" "else" "return" "struct" "enum" "impl" "match"] @keyword
