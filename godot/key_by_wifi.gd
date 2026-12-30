extends Node
## The Earth's key sent to the headset from a phone or a computer (earth_key.gd): while the headset shows the page that
## asks for it, and no longer, a page of the game's own on the same Wi-Fi, at the address the headset shows
## (menu/key_page.html): how to get a key, and the place to paste it. What's sent is tried with Google and kept as one put
## in any other way, and the phone is told what Google said.
##
## Others on that Wi-Fi find the address too, by asking every device there. So it ends in a number (CODE), another each
## time, which only who sees the headset's page knows: nobody else gets the page, or can send a key. After WRONG_MOST
## wrong ones there's no more asking.
## The network isn't trusted with it: the page has a lock made for this once (an RSA key's public half) and closes the key in
## it, the headset opens it with the half that never leaves it. A page elsewhere can't send one: it would need this one's
## word (TOKEN), which it can't read, and the address asked for has to be this device's.
## What this can't stop is somebody on that network who changes what passes there, and so the page itself: only https
## would, which a device at home has no certificate for.

const PAGE := "res://menu/key_page.html"
## What a phone's told that asked without the number, or with another
const LOST := "<!doctype html><meta name=viewport content='width=device-width'><title>Eternal Tide</title><body style='font: 20px sans-serif; margin: 2em'>Type the whole address the headset shows, with the number at its end."
const PORTS := [8080, 8081, 8090, 18080]
const BITS := 2048
## A request's most (bytes), how long one may take to come and to be answered (s), and how many at once
const MOST := 8192
const PATIENCE := 30.0
const AT_ONCE := 8
## The number's digits, and how many wrong ones are asked with till it's closed
const CODE := 4
const WRONG_MOST := 20

var keys
var address := ""
var code := ""
var wrong := 0
var closed := false
var host := ""
var server := TCPServer.new()
var crypto := Crypto.new()
var lock: Lock
## Whether anybody was given the page, with this lock in it
var given := false
var token := ""
## Those connected: {peer, bytes, since, waits}
var guests: Array[Dictionary] = []


## The lock, made on a thread of its own: it takes a second or so of the headset's
class Lock:
	var key: CryptoKey
	var task := WorkerThreadPool.add_task(func() -> void: key = Crypto.new().generate_rsa(BITS))

	func made() -> bool:
		return WorkerThreadPool.is_task_completed(task)

	func wait() -> void:
		WorkerThreadPool.wait_for_task_completion(task)


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	# (the last page's, if nobody was given it)
	lock = keys.lock if keys.lock != null else Lock.new()
	keys.lock = null
	token = crypto.generate_random_bytes(16).hex_encode()
	code = str(crypto.generate_random_bytes(4).decode_u32(0) % int(pow(10, CODE))).pad_zeros(CODE)
	for ip in own_addresses():
		for port in PORTS:
			if server.listen(port, ip) == OK:
				host = "%s:%d" % [ip, port]
				address = "http://%s/%s" % [host, code]
				return


func _exit_tree() -> void:
	server.stop()
	for guest in guests:
		guest["peer"].disconnect_from_host()
	# (left before it was made, it's the next page's, or let go of at the end: waited for here, it held the headset's
	# picture still for up to a second)
	if given:
		lock.wait()
	else:
		keys.lock = lock


## This device's addresses on a network at home, Wi-Fi's 192.168 ones first (a test's: this machine alone)
func own_addresses() -> Array:
	if keys.addresses != []:
		return keys.addresses
	var own := Array(IP.get_local_addresses()).filter(func(ip: String) -> bool:
		var parts := ip.split(".")
		return parts.size() == 4 and (ip.begins_with("192.168.") or parts[0] == "10" or (parts[0] == "172" and int(parts[1]) in range(16, 32))))
	own.sort_custom(func(a: String, b: String) -> bool: return a.begins_with("192.168.") and not b.begins_with("192.168."))
	return own


func _process(_delta: float) -> void:
	while server.is_connection_available():
		var peer := server.take_connection()
		if guests.size() >= AT_ONCE:
			peer.disconnect_from_host()
		else:
			guests.append({"peer": peer, "bytes": PackedByteArray(), "since": Time.get_ticks_msec(), "waits": false})
	for guest in guests.duplicate():
		if not serve(guest):
			guest["peer"].disconnect_from_host()
			guests.erase(guest)


## A guest's request read on, and answered once it's whole. Whether there's more to come
func serve(guest: Dictionary) -> bool:
	var peer: StreamPeerTCP = guest["peer"]
	peer.poll()
	if peer.get_status() != StreamPeerTCP.STATUS_CONNECTED or Time.get_ticks_msec() - guest["since"] > 1000.0 * PATIENCE:
		return false
	if guest["waits"]:
		return true
	var there := peer.get_available_bytes()
	if there > 0:
		guest["bytes"].append_array(peer.get_data(mini(there, MOST))[1])
	var bytes: PackedByteArray = guest["bytes"]
	if bytes.size() > MOST:
		return false
	var text := bytes.get_string_from_ascii()
	var ends := text.find("\r\n\r\n")
	if ends < 0:
		return true
	var head := text.left(ends).split("\r\n")
	var asked := head[0].split(" ")
	var said := {}
	for line in head.slice(1):
		said[line.get_slice(":", 0).to_lower()] = line.substr(line.find(":") + 1).strip_edges()
	if bytes.size() < ends + 4 + int(said.get("content-length", "0")):
		return true
	if asked.size() < 2 or said.get("host", "") != host:
		return reply(peer, "403 Forbidden", "text/plain", "")
	var path := asked[1].trim_suffix("/")
	if asked[0] == "GET" and path != "/" + code and (path == "" or path.trim_prefix("/").is_valid_int()):
		# (mistyped, or somebody trying them all)
		wrong += int(path != "")
		if wrong >= WRONG_MOST:
			close()
		return reply(peer, "404 Not Found", "text/html; charset=utf-8", LOST)
	if asked[0] == "GET" and path == "/" + code:
		# (its lock may still be in the making)
		if not lock.made():
			return true
		given = true
		return reply(peer, "200 OK", "text/html; charset=utf-8", page())
	if asked[0] == "POST" and asked[1] == "/key":
		var sent: Variant = JSON.parse_string(text.substr(ends + 4))
		if not sent is Dictionary or sent.get("token", "") != token or keys.asking != null:
			return reply(peer, "403 Forbidden", "text/plain", "")
		guest["waits"] = true
		var opened := crypto.decrypt(lock.key, Marshalls.base64_to_raw(str(sent.get("key", ""))))
		keys.try_key(opened.get_string_from_utf8(), func(word: String) -> void:
			reply(peer, "200 OK", "application/json", JSON.stringify({"good": word == "good", "words": keys.WORDS[word]}))
			guest["since"] = -INF)
		return true
	return reply(peer, "404 Not Found", "text/plain", "")


## Too many wrong numbers: nobody's served till the headset's page is opened anew, and it says so
func close() -> void:
	server.stop()
	closed = true
	address = ""
	keys.show_address()


## The page, with this once's lock in it: the public half's modulus, which a 2048 bit key's file (DER) has at its byte 33
func page() -> String:
	var public := Marshalls.base64_to_raw("".join(Array(lock.key.save_to_string(true).split("\n")).filter(func(line: String) -> bool: return not line.begins_with("-----"))))
	return FileAccess.get_file_as_string(PAGE).replace("{{TOKEN}}", token).replace("{{LOCK}}", public.slice(33, 289).hex_encode()).replace("{{COST}}", keys.COST)


func reply(peer: StreamPeerTCP, status: String, kind: String, body: String) -> bool:
	var bytes := body.to_utf8_buffer()
	peer.put_data(("HTTP/1.1 %s\r\nContent-Type: %s\r\nContent-Length: %d\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n" % [status, kind, bytes.size()]).to_ascii_buffer())
	peer.put_data(bytes)
	return false
