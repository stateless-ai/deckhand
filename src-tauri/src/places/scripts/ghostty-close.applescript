on run argv
	tell application id "com.mitchellh.ghostty"
		repeat with one in terminals
			if tty of one is (item 1 of argv) then
				close one
				return "closed"
			end if
		end repeat
	end tell
	return "gone"
end run
