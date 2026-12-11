(() => {
    const checkbox = document.querySelector('#checkxiexi');
    if (!checkbox) return;
    const wrapper = document.querySelector('#sensitiveInfoWrap');
    if (!wrapper || !wrapper.contains(checkbox) || checkbox.type !== 'checkbox' ||
        !wrapper.textContent.includes('填答者协议') || !wrapper.textContent.includes('隐私条款')) {
        throw Error('问卷协议选项结构发生变化，请在浏览器中手动勾选');
    }
    if (!checkbox.checked) checkbox.click();
    if (!checkbox.checked) throw Error('协议选项未能勾选，请在浏览器中手动勾选');
})()
