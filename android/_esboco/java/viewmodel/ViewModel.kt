package com.wdlctrl.syno

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.MutableLiveData
import com.wdlctrl.syno.model.Device
import com.wdlctrl.syno.model.CapabilityState
import com.wdlctrl.syno.util.Constants
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import java.util.concurrent.ConcurrentHashMap

class SynoApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        // Initialize UniFFI bindings
        // SynoCore.init(this)
    }
}

class MainViewModel(application: SynoApplication) : AndroidViewModel(application) {
    private val _devices = MutableLiveData<List<Device>>()
    val devices = _devices

    private val _selectedDevice = MutableLiveData<Device?>()
    val selectedDevice = _selectedDevice

    private val _capabilityStates = MutableLiveData<Map<String, CapabilityState>>()
    val capabilityStates = _capabilityStates

    private val _showPairing = MutableLiveData<Boolean>()
    val showPairing = _showPairing

    private val scope = CoroutineScope(Dispatchers.IO)

    init {
        loadDevices()
    }

    private fun loadDevices() {
        scope.launch {
            // Load from database
            // val deviceList = deviceDao.getAllDevices()
            // _devices.postValue(deviceList.map { it.toModel() })
            
            // Mock data for now
            _devices.postValue(listOf(
                Device(
                    id = "1",
                    name = "MacBook Pro",
                    platform = "macos",
                    osVersion = "macOS 14.4",
                    appVersion = "0.1.0",
                    isConnected = true
                ),
                Device(
                    id = "2",
                    name = "ThinkPad X1",
                    platform = "linux",
                    osVersion = "Ubuntu 24.04",
                    appVersion = "0.1.0",
                    isConnected = false
                )
            ))
        }
    }

    fun selectDevice(device: Device) {
        _selectedDevice.postValue(device)
        loadCapabilities(device.id)
    }

    private fun loadCapabilities(deviceId: String) {
        scope.launch {
            // Load from database
            // val states = capabilityDao.getStates(deviceId)
            // _capabilityStates.postValue(states.map { it.key to it.value.toState() }.toMap())
            
            // Mock data
            val states = mutableMapOf<String, CapabilityState>()
            Constants.ALL_CAPABILITIES.forEach { cap ->
                states[cap] = CapabilityState(
                    enabled = cap in listOf("ClipboardText", "FileTransfer", "Notifications"),
                    available = true,
                    allowed = true,
                    mutual = true,
                    requiresElevated = cap in Constants.ELEVATED_CAPABILITIES,
                    requiresAdb = cap in Constants.ADB_CAPABILITIES
                )
            }
            _capabilityStates.postValue(states)
        }
    }

    fun removeDevice(deviceId: String) {
        scope.launch {
            // deviceDao.delete(deviceId)
            _devices.postValue(_devices.value?.filter { it.id != deviceId } ?: emptyList())
            if (_selectedDevice.value?.id == deviceId) {
                _selectedDevice.postValue(_devices.value?.firstOrNull())
            }
        }
    }

    fun toggleCapability(capability: String, enabled: Boolean) {
        scope.launch {
            // capabilityDao.setEnabled(selectedDevice.value?.id ?: return@launch, capability, enabled)
            _capabilityStates.value?.let { states ->
                val newStates = states.toMutableMap()
                newStates[capability] = states[capability]?.copy(enabled = enabled) ?: CapabilityState(
                    enabled = enabled,
                    available = true,
                    allowed = true,
                    mutual = true,
                    requiresElevated = capability in Constants.ELEVATED_CAPABILITIES,
                    requiresAdb = capability in Constants.ADB_CAPABILITIES
                )
                _capabilityStates.postValue(newStates)
            }
        }
    }

    fun showPairing() {
        _showPairing.postValue(true)
    }

    fun sendClipboard() {
        scope.launch {
            // Get clipboard text and send to selected device
            // val text = clipboardManager.getText()
            // if (text != null) { synoCore.sendClipboardText(selectedDevice.value!!.id, text) }
        }
    }

    override fun onCleared() {
        scope.cancel()
        super.onCleared()
    }
}

class MainViewModelFactory : androidx.lifecycle.ViewModelProvider.Factory {
    @Suppress("UNCHECKED_CAST")
    override fun <T : androidx.lifecycle.ViewModel> create(modelClass: Class<T>): T {
        return MainViewModel(SynoApplication()) as T
    }
}