-- nvim --headless --clean +'luafile editors/neovim/test.lua', from the top of the
-- repository and with `rattle-guard` on the PATH. Exits with 1 if anything fails.
local here = vim.fn.fnamemodify(debug.getinfo(1, "S").source:sub(2), ":p:h")
vim.opt.rtp:append(here)
vim.cmd.runtime("ftdetect/rattle.lua")
vim.cmd.runtime("plugin/rattle_guard.lua")
vim.lsp.log.set_level("off")

local function check(what, ok)
  io.stdout:write((ok and "ok   " or "FAIL ") .. what .. "\n")
  if not ok then
    vim.cmd.cquit()
  end
end

local ok, err = pcall(function()
  local dir = vim.fn.tempname() .. " it's here"
  vim.fn.mkdir(dir .. "/src", "p")
  vim.fn.writefile({ "" }, dir .. "/MODULE.bazel")
  vim.fn.writefile({ "pub fn f(x: u8) -> u8", "    ensures { ⊤ }", "{ x }" }, dir .. "/src/lib.rt")
  require("rattle_guard").setup({})
  vim.cmd.edit(vim.fn.fnameescape(dir .. "/src/lib.rt"))
  check("a .rt file is Rattle", vim.bo.filetype == "rattle")
  check("the language server finds it", vim.wait(8000, function()
    return #vim.diagnostic.get(0) > 0
  end, 50))
  vim.cmd("RattleGuard")
  check("the quickfix list has it", vim.wait(8000, function()
    return #vim.fn.getqflist() > 0
  end, 50))
  local first = vim.fn.getqflist()[1]
  check("on its line", first.lnum == 2 and first.type == "E" and first.text:find("RG001") ~= nil)
  vim.cmd.cclose()
  vim.cmd("RattleGuard strength")
  check("other commands show their text", vim.wait(8000, function()
    return table.concat(vim.api.nvim_buf_get_lines(0, 0, -1, false), "\n"):find("0%%  f") ~= nil
  end, 50))
  local bin = vim.fn.tempname()
  vim.fn.mkdir(bin)
  vim.fn.writefile({}, bin .. "/rattle-guard.exe")
  local program = require("rattle_guard").program
  check("on Windows, only the PATH counts", program("rattle-guard", ".;;x;" .. bin) == bin .. "/rattle-guard.exe"
    and program("rattle-guard", ".;" .. "x"):find("not%-on") ~= nil)
end)
check("no error" .. (ok and "" or ": " .. tostring(err)), ok)
vim.cmd("qall!")
