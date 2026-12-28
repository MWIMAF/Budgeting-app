function bootDone() {
  document.getElementById("boot").remove();
}

function formatMoney(cents) {
  return (cents / 100).toLocaleString(undefined, {
    minimumFractionDigits: cents % 100 ? 2 : 0,
    maximumFractionDigits: 2,
  });
}

function formatDate(iso) {
  return new Date(iso + "T00:00").toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

function today() {
  const now = new Date();
  return new Date(now - now.getTimezoneOffset() * 60000).toISOString().slice(0, 10);
}

// The iPhone share sheet offers "Save to Files"; browsers without it download instead.
function saveFile(name, text) {
  const file = new File([text], name, { type: "application/json" });
  const download = () => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(file);
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  };
  if (navigator.canShare?.({ files: [file] })) {
    navigator.share({ files: [file] }).catch((error) => error.name === "AbortError" || download());
  } else {
    download();
  }
}

function pickedText(input) {
  const file = input.files[0];
  input.value = ""; // so picking the same file again still fires a change
  return file.text();
}

function keepOffline() {
  navigator.serviceWorker?.register("sw.js").catch(console.error);
  navigator.storage?.persist?.();
}
