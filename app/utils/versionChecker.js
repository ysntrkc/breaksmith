class VersionChecker {
  latest () {
    return fetch(
      'https://api.github.com/repos/ysntrkc/breaksmith/releases/latest',
      {
        method: 'GET',
        headers: { 'User-Agent': 'ysntrkc/breaksmith' },
        mode: 'cors',
        cache: 'default'
      })
      .then(response => response.text())
      .then(body => JSON.parse(body).tag_name)
      .catch(() => {})
  }
}

export default VersionChecker
