const params = new URLSearchParams(location.search);
const $ = (id) => document.getElementById(id);
const address = URL.parse(params.get('url') || '');
$('address').textContent = params.get('url');
if (params.get('why') === 'limit') {
  $('title').textContent = "Today's screen time is used up";
  $('why').textContent = 'It starts again tomorrow.';
  $('more').hidden = false;
  $('more').onsubmit = async (event) => {
    event.preventDefault();
    try {
      await call(`${PROXY}/pin`, { pin: event.target.pin.value });
      await chrome.storage.local.set({ lifted: dayKey() });
      if (address && ['http:', 'https:'].includes(address.protocol)) location.replace(address.href);
    } catch (e) { $('message').textContent = e.message; }
  };
} else $('why').textContent = params.get('why');
