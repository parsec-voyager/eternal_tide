# A key for Earth

Earth in Eternal Tide is Google's: photographs of the whole planet, as shapes to fly between. Google gives them to
whoever asks with a key of their own, so the game has none in it, and Earth stays locked until you put yours in. Everything
else in the game works without one.

You need a Google account and a payment card. Flying there as most people would costs nothing, and you can set a limit so
that it stays that way (step 4).

**Not in the European Economic Area.** Google doesn't offer its 3D tiles to accounts billed there
([its page about it](https://developers.google.com/maps/comms/eea/map-tiles)). A key from such an account is
refused, and there's nothing the game can do about it.

## Getting one

Google's console moves its buttons now and then; the names below are those of October 2026.

1. **A project, with billing.** Sign in to [Google's console](https://console.cloud.google.com/projectselector/billing),
   create a project (any name), and link a billing account to it. Google asks for a card here, even for what's free.
2. **The Map Tiles API.** With that project chosen, open the
   [Map Tiles API](https://console.cloud.google.com/apis/library/tile.googleapis.com) and press Enable.
3. **The key.** Under [Credentials](https://console.cloud.google.com/projectselector/google/maps-apis/credentials) choose
   Create credentials, then API key. Under its API restrictions, allow it the Map Tiles API and nothing else: if anybody
   else ever gets hold of it, that's all they can use it for. Leave its application restrictions at None.
4. **A limit.** Under [Quotas](https://console.cloud.google.com/google/maps-apis/quotas) pick the Map Tiles API, find the
   3D tiles' root requests a day, and set it to 30. Thirty a day are at most 930 a month, and the first 1,000 are free.
5. **A few minutes' wait.** A key and an API turned on just now aren't known everywhere at Google yet.

## Putting it in

**On a Windows PC, a Mac or Linux:** in the menu, choose Worlds, then Earth. Copy the key, and press "Paste the key".

**In a Quest headset**, nobody has to type it. In the menu, choose Worlds, then Earth. The page shows an address, like
`http://192.168.1.23:8080/4711`. Open that on your phone or a computer on the same Wi-Fi, paste the key there and send it.
The number at its end is another each time, so that nobody else on the Wi-Fi can send a key. Keep the headset on meanwhile,
with that page open: two taps on the headset's side let you see your phone. Or copy the key in the headset's own browser,
and press "Paste the key" in the game.

The game asks Google whether the key works, which costs nothing, and says what to do if it doesn't.

## What it costs

Google counts how often Earth is started: once each time you open the game and fly there, and once more after every three
hours or more of flying there. Going to other worlds and back doesn't count. 1,000 starts a month are free, then the next
1,000 cost $6. Those are Google's prices of October 2026;
[today's](https://developers.google.com/maps/documentation/tile/usage-and-billing) are under Photorealistic 3D Tiles. The
game never flies to Earth by itself: only when you pick it, or while you follow a pilot who does (Follow a Pilot, in the
settings).

The game counts its starts too, and makes no more than 30 in 24 hours. Worlds, Earth shows how many are used, and with
Fewer and More you choose how many it may make. Each device counts its own, so the limit at Google (step 4) is the one
that holds for all of them together.

## Where the key is, and how to take it away

It's in a file of the game's own on that device alone, `google_maps_key`, and goes to nobody but Google. It isn't in the
game's settings, its messages or its recordings of flights, so you can send those with a report. On its way from your phone
to the headset it's locked so that only the headset can read it.

To remove it: Worlds, Earth and "Remove the key", or in the settings, under Maps, "Google Key for Earth". To end the key
itself, also for whoever may have a copy, delete it in Google's console, under Credentials.

## Whose it is

Earth is made with features and content of Google Maps.
[Google's terms](https://maps.google.com/help/terms_maps/) and its [privacy policy](https://policies.google.com/privacy)
hold for those, and your agreement with Google is your own: this game isn't Google's, and Google has no part in it.
