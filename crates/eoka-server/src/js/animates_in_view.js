document.getAnimations().some(({ playState, timeline, effect }) => {
  const target = effect?.target;
  if (playState !== "running" || !(timeline instanceof DocumentTimeline)) return false;
  if (!target?.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false;
  const box = target.getBoundingClientRect();
  return box.bottom > 0 && box.right > 0 && box.top < innerHeight && box.left < innerWidth;
})
