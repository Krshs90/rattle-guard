if vim.g.loaded_rattle_guard then
  return
end
vim.g.loaded_rattle_guard = true
require("rattle_guard").start()
