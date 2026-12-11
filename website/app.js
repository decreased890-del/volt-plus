(() => {
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  const items = document.querySelectorAll('.reveal');
  if ('IntersectionObserver' in window && !reducedMotion.matches) {
    const observer = new IntersectionObserver(entries => {
      entries.forEach(entry => {
        if (entry.isIntersecting) {
          entry.target.classList.add('visible');
          observer.unobserve(entry.target);
        }
      });
    }, { threshold: 0.12, rootMargin: '0px 0px -25px 0px' });
    items.forEach(item => observer.observe(item));
  } else items.forEach(item => item.classList.add('visible'));

  const buttons = [...document.querySelectorAll('.download-button')];
  const status = document.getElementById('release-status');
  buttons.forEach(button => button.addEventListener('click', event => {
    if (button.getAttribute('aria-disabled') === 'true') {
      event.preventDefault();
      status.textContent = 'Downloads are temporarily unavailable. Please try again shortly.';
    }
  }));
  async function updateRelease() {
    try {
      const response = await fetch('latest-release.json', { cache: 'no-store' });
      if (!response.ok) throw new Error('Manifest unavailable');
      const release = await response.json();
      if (release.status !== 'ready') throw new Error('Release unavailable');
      const expected = { arm64: 'Volt-Plus-arm64-v8a.apk', armv7: 'Volt-Plus-armeabi-v7a.apk', universal: 'Volt-Plus-universal.apk' };
      for (const button of buttons) {
        const abi = button.dataset.abi;
        const asset = release.assets?.[abi];
        if (!asset || asset.filename !== expected[abi] || asset.url !== `./downloads/${expected[abi]}`) throw new Error('Invalid release manifest');
      }
      document.getElementById('release-version').textContent = release.tag_name || release.version || 'LATEST';
      for (const button of buttons) {
        const asset = release.assets[button.dataset.abi];
        button.href = asset.url;
        button.download = asset.filename;
        button.removeAttribute('aria-disabled');
        document.querySelector(`[data-size="${button.dataset.abi}"]`).textContent = asset.size_mb || 'APK';
      }
      status.textContent = 'Signed release · Direct download';
    } catch (_) {
      status.textContent = 'Downloads temporarily unavailable';
    }
  }
  updateRelease();
})();
