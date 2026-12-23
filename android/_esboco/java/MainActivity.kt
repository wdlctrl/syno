package com.wdlctrl.syno

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.lifecycle.viewmodel.compose.viewModel
import com.wdlctrl.syno.ui.screens.MainScreen
import com.wdlctrl.syno.ui.theme.SynoTheme
import com.wdlctrl.syno.viewmodel.MainViewModel
import com.wdlctrl.syno.viewmodel.MainViewModelFactory

class MainActivity : ComponentActivity() {
    private val viewModel: MainViewModel by viewModels { MainViewModelFactory() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            SynoTheme {
                MainScreen(
                    devices = viewModel.devices.value,
                    selectedDevice = viewModel.selectedDevice.value,
                    onDeviceClick = { device ->
                        viewModel.selectDevice(device)
                    },
                    onDeviceLongClick = { device ->
                        // Show context menu
                    },
                    onDeviceDelete = { device ->
                        viewModel.removeDevice(device.id)
                    },
                    onPairClick = { viewModel.showPairing() },
                    onSendClipboard = { viewModel.sendClipboard() },
                    capabilityStates = viewModel.capabilityStates.value,
                    onCapabilityToggle = { cap, enabled ->
                        viewModel.toggleCapability(cap, enabled)
                    }
                )
            }
        }
    }
}