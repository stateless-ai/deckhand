on run argv
	tell application id "com.mitchellh.ghostty"
		set wanted to new surface configuration from {command:(item 1 of argv)}
		new window with configuration wanted
		activate
	end tell
	return "opened"
end run
