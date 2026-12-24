on run argv
	tell application id "com.mitchellh.ghostty"
		repeat with one in terminals
			if tty of one is (item 1 of argv) then
				input text (item 2 of argv) to one
				send key "enter" to one
				return "found"
			end if
		end repeat
	end tell
	return "gone"
end run
