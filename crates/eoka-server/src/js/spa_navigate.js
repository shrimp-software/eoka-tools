((routerType, path) => {
  const result = { success: false, error: null };

  try {
    switch (routerType) {
      case 'nextjs':
        if (window.next?.router?.push) {
          window.next.router.push(path);
          result.success = true;
        } else {
          history.pushState({}, '', path);
          window.dispatchEvent(new PopStateEvent('popstate', { state: {} }));
          result.success = true;
        }
        break;

      case 'vue-router':
        const vueApp = document.querySelector('[data-v-app]')?.__vue_app__;
        const router = vueApp?.config?.globalProperties?.$router;
        if (router) {
          router.push(path);
          result.success = true;
        } else {
          const vue2Router = document.querySelector('#app')?.__vue__?.$router;
          if (vue2Router) {
            vue2Router.push(path);
            result.success = true;
          } else {
            result.error = 'Vue router not found';
          }
        }
        break;

      default:
        history.pushState({}, '', path);
        window.dispatchEvent(new PopStateEvent('popstate', { state: {} }));
        result.success = true;
        break;
    }
  } catch (e) {
    result.error = e.message || String(e);
  }

  return JSON.stringify(result);
})
