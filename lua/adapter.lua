-- bullpen's one adapter to Rex in Lua, as cli/src/rex/ is the command line's: resolving a
-- pane, submitting a message to it, reading its live screen or all of it, and running a
-- command on its session's host. docs/rex.md says where each is used and why.
--
--   local panes = dofile(here .. "adapter.lua").new()   -- or .new(a_fake_rex) in a test
--   panes.resolve_block(target)          -- a handle (1.0.2) or { id, session_id }; nil, why
--   panes.submit(block, text)            -- paste and Enter as one input, else type, then Enter
--   panes.read_screen(block)             -- the live screen's text, or nil where Rex can't
--   panes.read_all(block)                -- the whole terminal's text
--   panes.exec_on_session(argv, opts)    -- { ok, code, output }, on the session's host
--   panes.forget(block)                  -- the pane closed: drop its handle
--
-- What Rex can do is found once, when the adapter is made: `rex.block` callable (1.0.2's
-- handles, with the terminal's `input` and `format`'s `area`) and `rex.exec.session`.
-- Handles are kept per block ID for the adapter's life (the watcher's), with what each
-- target (an ID or a label) resolved to; `forget` drops a block's handle and every target
-- that led to it, so a label taken by a new pane is resolved again.
-- A name with `guess102` in it is a shape not yet checked against a real 1.0.2 server.

local M = {}

local TERMINAL = "com.superlogical.terminal"
local ENTER_AFTER = 0.1

local LIVE_AREA_GUESS102 = { from = { tag = "active", x = 0, y = 0 } }

local function input_parts_guess102(text)
  return { { paste = text }, { key = "enter" } }
end

local function callable(v)
  if type(v) == "function" then return true end
  local mt = type(v) == "table" and getmetatable(v)
  return type(mt) == "table" and mt.__call ~= nil
end

local function without_end_breaks(text)
  return (text:gsub("[\r\n]+$", ""))
end

function M.new(rx)
  rx = rx or rex
  local A = {
    has = {
      handles = callable(rx.block),
      session_exec = type(rx.exec) == "table" and rx.exec.session ~= nil,
    },
  }
  local handles, ids = {}, {}

  local function resolved_old(target)
    local r = rx.call("target.resolve", { kinds = { "block" }, queries = { target } })
    local found = r and r.results and r.results[1]
    if not found or found.status ~= "resolved" then
      return nil, found and found.reason or "no such block"
    end
    return { id = found.target.block_id, session_id = found.target.session_id }
  end

  function A.resolve_block(target)
    local known = ids[target] and handles[ids[target]]
    if known then return known end
    local b, why
    if A.has.handles then
      b, why = rx.block(target)
    else
      b, why = resolved_old(target)
    end
    if b then
      ids[target], handles[b.id] = b.id, b
    end
    return b, why
  end

  local function call(block, method, args)
    local b, why = A.resolve_block(block)
    if not b then return nil, why end
    if A.has.handles then return b:call(method, args) end
    args.block_id, args.session_id = b.id, b.session_id
    return rx.block.call(TERMINAL, method, args)
  end

  function A.submit(block, text)
    text = without_end_breaks(text)
    if A.has.handles then
      return call(block, "input", { parts = input_parts_guess102(text) })
    end
    local r, why = call(block, "write", { data = text })
    if not r then return nil, why end
    rx.after(ENTER_AFTER, function() call(block, "write", { data = "\r" }) end)
    return r
  end

  function A.read_screen(block)
    if not A.has.handles then return nil end
    local r = call(block, "format", { format = "text", area = LIVE_AREA_GUESS102 })
    return r and r.content
  end

  function A.read_all(block)
    local r, why = call(block, "format", { format = "text" })
    if not r then return nil, why end
    return r.content
  end

  function A.exec_on_session(argv, opts)
    if A.has.session_exec then return rx.exec.session(argv, opts) end
    local here = {}
    for k, v in pairs(opts or {}) do
      if k ~= "block" and k ~= "interactive" then here[k] = v end
    end
    local r, why = rx.exec(argv, here)
    if not r then return nil, why end
    return { ok = r.ok, code = r.code, output = (r.stdout or "") .. (r.stderr or "") }
  end

  function A.forget(block)
    handles[block] = nil
    for target, id in pairs(ids) do
      if id == block then ids[target] = nil end
    end
  end

  return A
end

return M
