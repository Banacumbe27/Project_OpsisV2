// Preserve existing shared folder choices until a model-specific choice is made.
export function modelEnabled(preferences, path, model) {
  const choice = preferences.folderModels?.[path]?.[model]
  if (typeof choice === 'boolean') return choice
  return preferences.scope !== 'selected' || preferences.folders.includes(path)
}
export function foldersForModel(folders, preferences, model) {
  return folders.filter(folder => folder.enabled && folder.path.trim() && !folder.error && modelEnabled(preferences, folder.path, model))
    .map(folder => ({ path: folder.path, recursive: folder.recursive !== false }))
}
