-- Findings as you type come from the language server. `:RattleGuard` runs the
-- program on the whole project and puts what it finds in the quickfix list.
local M = {}

local config = {
  -- The program, if it isn't on your PATH.
  cmd = "rattle-guard",
  -- The least severe finding to show while you write.
  minimum_severity = "medium",
  -- Which answers each contract lets through, above its function.
  answers = true,
}

local function tell(text, level)
  vim.notify("rattle-guard: " .. text, level or vim.log.levels.INFO)
end

-- Windows looks for a program in the current folder first, so a project could
-- bring its own `rattle-guard.exe`. This looks only on the PATH.
function M.program(name, path)
  if (vim.fn.has("win32") == 0 and not path) or name:find("[/\\]") then
    return name
  end
  for dir in vim.gsplit(path or vim.env.PATH or "", ";", { trimempty = true }) do
    local file = vim.fs.joinpath(dir, name:gsub("%.exe$", "") .. ".exe")
    if (dir:find("^%a:[/\\]") or dir:find("^[/\\]")) and vim.uv.fs_stat(file) then
      return file
    end
  end
  return name .. "-is-not-on-your-PATH"
end

local function root()
  return vim.fs.root(0, { "MODULE.bazel", ".git" }) or vim.fn.getcwd()
end

-- The findings of `rattle-guard scan`, as entries of the quickfix list.
function M.entries(lines, dir)
  local out = {}
  local types = { critical = "E", high = "E", medium = "W", low = "I", info = "N" }
  for _, line in ipairs(lines) do
    local file, row, col, severity, text = line:match("^(.-):(%d+):(%d+): (%a+): (.*)$")
    if file and types[severity] then
      out[#out + 1] = {
        filename = vim.fs.joinpath(dir, file),
        lnum = tonumber(row),
        col = tonumber(col),
        type = types[severity],
        text = text,
      }
    end
  end
  return out
end

-- Runs without a shell, so a name in the project can't be read as a command.
local function run(args, done)
  local dir = root()
  local ok, err = pcall(vim.system, vim.list_extend({ M.program(config.cmd) }, args), { cwd = dir, text = true }, function(result)
    vim.schedule(function()
      done(result, dir)
    end)
  end)
  if not ok then
    tell("can't start " .. config.cmd .. ": " .. tostring(err), vim.log.levels.ERROR)
  end
end

function M.scan(args)
  run(vim.list_extend({ "scan", ".", "--format", "short" }, args or {}), function(result, dir)
    if result.code ~= 0 and result.code ~= 1 then
      return tell(vim.trim(result.stderr), vim.log.levels.ERROR)
    end
    local entries = M.entries(vim.split(result.stdout, "\n", { trimempty = true }), dir)
    vim.fn.setqflist({}, " ", { title = "rattle-guard", items = entries })
    if #entries == 0 then
      vim.cmd.cclose()
      return tell("no findings")
    end
    vim.cmd.copen()
  end)
end

-- The other commands print text, which goes in a window of its own.
function M.show(args)
  run(vim.list_extend(vim.deepcopy(args), { "--no-color" }), function(result)
    local text = vim.trim(result.stdout .. result.stderr)
    local buffer = vim.api.nvim_create_buf(false, true)
    vim.api.nvim_buf_set_lines(buffer, 0, -1, false, vim.split(text, "\n"))
    vim.bo[buffer].bufhidden = "wipe"
    vim.bo[buffer].modifiable = false
    if args[1] == "fix" then
      vim.bo[buffer].filetype = "diff"
    end
    vim.cmd.split()
    vim.api.nvim_win_set_buf(0, buffer)
  end)
end

local COMMANDS = { "scan", "strength", "passes", "cheat", "suggest", "says", "fix", "prove", "deps" }

function M.command(opts)
  local args = vim.deepcopy(opts.fargs)
  if #args == 0 or args[1] == "scan" then
    return M.scan(vim.list_slice(args, 2))
  end
  if not vim.tbl_contains(COMMANDS, args[1]) then
    return tell("there is no `" .. args[1] .. "` here", vim.log.levels.ERROR)
  end
  M.show(args)
end

function M.setup(opts)
  config = vim.tbl_extend("force", config, opts or {})
  vim.lsp.config("rattle_guard", {
    cmd = { M.program(config.cmd), "lsp" },
    init_options = { minimumSeverity = config.minimum_severity },
  })
end

function M.start()
  vim.api.nvim_create_user_command("RattleGuard", M.command, {
    nargs = "*",
    desc = "Check the contracts of this project",
    complete = function(lead, line)
      if #vim.split(line, "%s+") > 2 then
        return {}
      end
      return vim.tbl_filter(function(name)
        return vim.startswith(name, lead)
      end, COMMANDS)
    end,
  })
  vim.api.nvim_create_autocmd("LspAttach", {
    group = vim.api.nvim_create_augroup("rattle_guard", {}),
    callback = function(event)
      local client = vim.lsp.get_client_by_id(event.data.client_id)
      if not client or client.name ~= "rattle_guard" or not config.answers then
        return
      end
      if vim.lsp.codelens.enable then
        vim.lsp.codelens.enable(true, { bufnr = event.buf })
      end
    end,
  })
  vim.lsp.enable("rattle_guard")
end

return M
