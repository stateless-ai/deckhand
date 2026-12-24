on run argv
	-- Its shell makes way, so the window ends with the agent's screen.
	tell application id "com.apple.Terminal"
		do script "exec " & (item 1 of argv)
		activate
	end tell
	return "opened"
end run
